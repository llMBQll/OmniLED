use windows::{
    Win32::{
        Foundation::{
            CloseHandle, ERROR_NO_DATA, ERROR_PIPE_CONNECTED, HANDLE, HLOCAL, INVALID_HANDLE_VALUE,
            LocalFree,
        },
        Security::{
            Authorization::{
                ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
            },
            PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES,
        },
        Storage::FileSystem::{FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_ACCESS_OUTBOUND, WriteFile},
        System::Pipes::{
            ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, PIPE_REJECT_REMOTE_CLIENTS,
            PIPE_TYPE_BYTE, PIPE_UNLIMITED_INSTANCES, PIPE_WAIT,
        },
    },
    core::{HSTRING, PCWSTR, w},
};

pub struct PipeListener {
    path: HSTRING,
    pending: Pipe,
}

impl PipeListener {
    pub fn bind(name: &str) -> std::io::Result<Self> {
        let path = HSTRING::from(format!(r"\\.\pipe\{name}"));
        let pending = Self::create_pipe(&path, true)?;
        Ok(Self { path, pending })
    }

    pub fn accept(&mut self) -> std::io::Result<Pipe> {
        loop {
            match unsafe { ConnectNamedPipe(self.pending.handle, None) } {
                Ok(()) => break,
                // Client already connected before calling `ConnectNamedPipe`, this is fine
                Err(error) if error.code() == ERROR_PIPE_CONNECTED.to_hresult() => break,
                // Client already connected *and* disconnected before calling `ConnectNamedPipe`, cleanup and try again
                Err(error) if error.code() == ERROR_NO_DATA.to_hresult() => unsafe {
                    DisconnectNamedPipe(self.pending.handle)?;
                },
                Err(error) => return Err(error.into()),
            };
        }

        // Pending is connected now, return it and replace it with a fresh pipe object
        let next = Self::create_pipe(&self.path, false)?;
        Ok(std::mem::replace(&mut self.pending, next))
    }

    fn create_pipe(path: &HSTRING, first: bool) -> std::io::Result<Pipe> {
        // Read only for interactive users, full access for owner.
        const SECURITY_DESCRIPTOR: PCWSTR = w!("D:(A;;GR;;;IU)(A;;GA;;;OW)");

        // Make sure we are the owner and some other process didn't use the name already
        let mode = if first {
            PIPE_ACCESS_OUTBOUND | FILE_FLAG_FIRST_PIPE_INSTANCE
        } else {
            PIPE_ACCESS_OUTBOUND
        };

        unsafe {
            let mut descriptor = PSECURITY_DESCRIPTOR::default();
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                SECURITY_DESCRIPTOR,
                SDDL_REVISION_1,
                &mut descriptor,
                None,
            )?;

            let security_attrs = SECURITY_ATTRIBUTES {
                nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
                lpSecurityDescriptor: descriptor.0,
                bInheritHandle: false.into(),
            };

            let handle = CreateNamedPipeW(
                path,
                mode,
                PIPE_TYPE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
                PIPE_UNLIMITED_INSTANCES,
                64,
                0,
                0,
                Some(&security_attrs),
            );
            let error = std::io::Error::last_os_error();
            let _ = LocalFree(Some(HLOCAL(descriptor.0)));

            if handle == INVALID_HANDLE_VALUE {
                return Err(error);
            }

            Ok(Pipe { handle })
        }
    }
}

pub struct Pipe {
    handle: HANDLE,
}

unsafe impl Send for Pipe {}

impl Pipe {
    pub fn write_all(&self, bytes: &[u8]) -> std::io::Result<()> {
        let mut written = 0;
        unsafe { WriteFile(self.handle, Some(bytes), Some(&mut written), None)? };
        match written as usize == bytes.len() {
            true => Ok(()),
            false => Err(std::io::ErrorKind::WriteZero.into()),
        }
    }
}

impl Drop for Pipe {
    fn drop(&mut self) {
        unsafe {
            let _ = DisconnectNamedPipe(self.handle);
            let _ = CloseHandle(self.handle);
        }
    }
}
