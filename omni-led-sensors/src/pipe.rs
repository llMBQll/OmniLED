use windows::{
    Win32::{
        Foundation::{
            CloseHandle, ERROR_PIPE_CONNECTED, HANDLE, HLOCAL, INVALID_HANDLE_VALUE, LocalFree,
        },
        Security::Authorization::{
            ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
        },
        Security::PSECURITY_DESCRIPTOR,
        Storage::FileSystem::{FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_ACCESS_OUTBOUND, WriteFile},
        System::Pipes::{
            ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, PIPE_REJECT_REMOTE_CLIENTS,
            PIPE_TYPE_BYTE,
        },
    },
    core::{PCWSTR, w},
};

pub struct Pipe(HANDLE);

impl Pipe {
    pub fn create() -> std::io::Result<Self> {
        // Read only for interactive users, full access for system and admininstators
        const SECURITY_DESCRIPTOR: PCWSTR = w!("D:(A;;GR;;;IU)(A;;GA;;;SY)(A;;GA;;;BA)");
        const NAME: PCWSTR = w!(r"\\.\pipe\omni-led-sensors");

        unsafe {
            let mut descriptor = PSECURITY_DESCRIPTOR::default();
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                SECURITY_DESCRIPTOR,
                SDDL_REVISION_1,
                &mut descriptor,
                None,
            )?;

            let handle = CreateNamedPipeW(
                NAME,
                PIPE_ACCESS_OUTBOUND | FILE_FLAG_FIRST_PIPE_INSTANCE,
                PIPE_TYPE_BYTE | PIPE_REJECT_REMOTE_CLIENTS,
                1,
                64,
                0,
                0,
                None,
            );
            let error = std::io::Error::last_os_error();
            let _ = LocalFree(Some(HLOCAL(descriptor.0)));

            if handle == INVALID_HANDLE_VALUE {
                return Err(error);
            }
            Ok(Self(handle))
        }
    }

    pub fn connect(&self) -> std::io::Result<()> {
        match unsafe { ConnectNamedPipe(self.0, None) } {
            Ok(()) => Ok(()),
            Err(error) if error.code() == ERROR_PIPE_CONNECTED.to_hresult() => Ok(()),
            Err(error) => Err(error.into()),
        }
    }

    pub fn disconnect(&self) {
        unsafe {
            let _ = DisconnectNamedPipe(self.0);
        }
    }

    pub fn write_all(&self, bytes: &[u8]) -> std::io::Result<()> {
        let mut written = 0;
        unsafe { WriteFile(self.0, Some(bytes), Some(&mut written), None)? };
        match written as usize == bytes.len() {
            true => Ok(()),
            false => Err(std::io::ErrorKind::WriteZero.into()),
        }
    }
}

impl Drop for Pipe {
    fn drop(&mut self) {
        unsafe {
            let _ = DisconnectNamedPipe(self.0);
            let _ = CloseHandle(self.0);
        }
    }
}

unsafe impl Send for Pipe {}
