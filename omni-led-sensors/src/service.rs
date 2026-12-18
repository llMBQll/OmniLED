// Loosely inspired by https://learn.microsoft.com/en-us/windows/win32/ipc/multithreaded-pipe-server

use omni_led_sensors::{PIPE_NAME, SensorData};
use std::cell::LazyCell;
use std::os::windows::io::AsRawHandle;
use std::sync::Mutex;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};
use std::{io, process};
use windows::Win32::Foundation::{ERROR_OPERATION_ABORTED, HANDLE};
use windows::Win32::System::EventLog::{
    DeregisterEventSource, EVENTLOG_ERROR_TYPE, RegisterEventSourceW, ReportEventW,
};
use windows::Win32::System::IO::CancelSynchronousIo;
use windows::core::{HSTRING, PCWSTR, w};
use windows_services::{Command, Service, State};

use crate::pipe::{Pipe, PipeListener};
use crate::reader::Reader;

const UPDATE_INTERVAL: Duration = Duration::from_secs(1);

enum Event {
    Connected(Pipe),
    Stop,
}

pub fn run() {
    let worker = Mutex::new(None::<(Sender<Event>, JoinHandle<()>)>);
    let stop_worker = || {
        if let Some((events, handle)) = worker.lock().unwrap().take() {
            let _ = events.send(Event::Stop);
            if handle.join().is_err() {
                report_error("Sensor worker panicked");
            }
        }
    };
    let mut service = Service::new();
    let result = service
        .can_stop()
        .can_fallback(|_| {
            println!("Running omni-led-sensors, press Enter to stop");
            let _ = io::stdin().read_line(&mut String::new());
        })
        .run(|service, command| match command {
            Command::Start => {
                let (events_tx, events_rx) = mpsc::channel();
                let service =
                    (!service.handle().is_null()).then_some(service as *const Service as usize);
                let handle = thread::spawn({
                    let events_tx = events_tx.clone();
                    move || serve(service, events_tx, events_rx)
                });
                *worker.lock().unwrap() = Some((events_tx, handle));
            }
            Command::Stop => stop_worker(),
            _ => {}
        });

    // Automatic shutdown after the last client leaves has no Stop callback.
    stop_worker();
    if let Err(error) = result {
        report_error(&format!("Could not run the sensor service: {error}"));
        process::exit(1);
    }
}

fn serve(service: Option<usize>, tx: Sender<Event>, rx: Receiver<Event>) {
    let listener = thread::spawn(move || accept_clients(PIPE_NAME, tx));
    let reader = LazyCell::new(|| {
        Reader::load()
            .map_err(|error| {
                report_error(&format!("Could not load the .NET sensor reader: {error}"))
            })
            .ok()
    });
    let mut failures = 0;
    stream(rx, service.is_some(), UPDATE_INTERVAL, || {
        let value = reader.as_ref().map_or(f32::NAN, Reader::read);
        sensor_sample(value, &mut failures, report_error)
    });
    cancel_and_join(listener);

    if let Some(address) = service {
        // SAFETY: run keeps the service in place and joins us before dropping it.
        let service = unsafe { &*(address as *const Service) };
        while service.state() == State::StartPending {
            thread::yield_now();
        }
        // windows-services reports Stopped itself for an explicit stop or shutdown.
        if service.state() == State::Running {
            service.set_state(State::StopPending);
            service.set_state(State::Stopped);
        }
    }
}

fn sensor_sample(value: f32, failures: &mut u8, report: impl FnOnce(&str)) -> f32 {
    const LIMIT: u8 = 3;
    let failed = value == f32::NEG_INFINITY;
    // Stop counting after the first persistent failure for this service run.
    if *failures < LIMIT {
        *failures = if failed { *failures + 1 } else { 0 };
        if *failures == LIMIT {
            report("CPU sensor reads repeatedly failed. Check the PawnIO driver.");
        }
    }
    if failed { f32::NAN } else { value }
}

fn accept_clients(name: &str, events: Sender<Event>) {
    let mut listener = match PipeListener::bind(name) {
        Ok(listener) => listener,
        Err(error) => {
            report_error(&format!("Could not create the sensor pipe: {error}"));
            let _ = events.send(Event::Stop);
            return;
        }
    };

    loop {
        let pipe = match listener.accept() {
            Ok(pipe) => pipe,
            Err(error) => {
                if error.raw_os_error() != Some(ERROR_OPERATION_ABORTED.0 as i32) {
                    report_error(&format!("Sensor pipe listener failed: {error}"));
                }
                break;
            }
        };
        if events.send(Event::Connected(pipe)).is_err() {
            return;
        }
    }

    let _ = events.send(Event::Stop);
}

fn stream(
    events: Receiver<Event>,
    stop_when_idle: bool,
    interval: Duration,
    mut read: impl FnMut() -> f32,
) {
    let mut clients = Vec::new();
    let mut next_sample = Instant::now() + interval;
    loop {
        let event = if clients.is_empty() && !stop_when_idle {
            events.recv().map_err(|_| RecvTimeoutError::Disconnected)
        } else {
            events.recv_timeout(next_sample.saturating_duration_since(Instant::now()))
        };
        match event {
            Ok(Event::Connected(pipe)) => {
                let (tx, rx) = mpsc::sync_channel::<[u8; size_of::<SensorData>()]>(1);
                let writer = thread::spawn(move || {
                    for sample in rx {
                        if pipe.write_all(&sample).is_err() {
                            break;
                        }
                    }
                });
                clients.push((tx, writer));
            }
            Ok(Event::Stop) | Err(RecvTimeoutError::Disconnected) => break,
            Err(RecvTimeoutError::Timeout) => {
                clients.retain(|(_, writer)| !writer.is_finished());
                if clients.is_empty() {
                    if stop_when_idle {
                        break;
                    }
                    continue;
                }
                let sample = SensorData {
                    cpu_temperature: read(),
                }
                .to_le_bytes();
                for (tx, _) in &clients {
                    let _ = tx.try_send(sample);
                }
                next_sample = Instant::now() + interval;
            }
        }
    }

    for (tx, writer) in clients {
        drop(tx);
        cancel_and_join(writer);
    }
}

fn cancel_and_join(handle: JoinHandle<()>) {
    while !handle.is_finished() {
        unsafe {
            let _ = CancelSynchronousIo(HANDLE(handle.as_raw_handle()));
        }
        thread::sleep(Duration::from_millis(1));
    }
    _ = handle.join();
}

fn report_error(message: &str) {
    eprintln!("{message}");

    let message = HSTRING::from(message);
    unsafe {
        if let Ok(source) = RegisterEventSourceW(None, w!("OmniLedSensors")) {
            let _ = ReportEventW(
                source,
                EVENTLOG_ERROR_TYPE,
                0,
                1,
                None,
                0,
                Some(&[PCWSTR(message.as_ptr())]),
                None,
            );
            let _ = DeregisterEventSource(source);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::File;

    const TIMEOUT: Duration = Duration::from_secs(5);
    const INTERVAL: Duration = Duration::from_millis(20);

    fn spawn(task: impl FnOnce() + Send + 'static) -> Receiver<()> {
        let (done, finished) = mpsc::channel();
        thread::spawn(move || {
            task();
            done.send(()).unwrap();
        });
        finished
    }

    fn test_pipe_name() -> String {
        format!("{PIPE_NAME}-{}-{:?}", process::id(), thread::current().id())
    }

    fn with_pipe(test: fn(&str, PipeListener)) {
        let finished = spawn(move || {
            let name = test_pipe_name();
            let listener = PipeListener::bind(&name).unwrap();
            test(&format!(r"\\.\pipe\{name}"), listener);
        });
        finished.recv_timeout(TIMEOUT).unwrap();
    }

    fn sample(client: &mut File) -> f32 {
        SensorData::read_from(client).unwrap().cpu_temperature
    }

    #[test]
    fn name_is_exclusive_until_listener_is_dropped() {
        let name = test_pipe_name();
        let listener = PipeListener::bind(&name).unwrap();

        assert!(PipeListener::bind(&name).is_err());

        drop(listener);
        PipeListener::bind(&name).unwrap();
    }

    #[test]
    fn accepts_early_connection_and_detects_disconnect() {
        with_pipe(|path, mut listener| {
            let mut client = File::open(path).unwrap();

            let pipe = listener.accept().unwrap();
            let bytes = SensorData {
                cpu_temperature: 42.5,
            }
            .to_le_bytes();
            pipe.write_all(&bytes).unwrap();

            assert_eq!(sample(&mut client), 42.5);

            drop(client);
            assert!(pipe.write_all(&bytes).is_err());
        });
    }

    #[test]
    fn accepts_next_client_after_disconnect_before_accept() {
        with_pipe(|path, mut listener| {
            let client = File::open(path).unwrap();
            drop(client);

            let server = thread::spawn(move || listener.accept().unwrap());

            // Needs a few retries until `listener.accept()` reopens the pipe instance
            let mut client = loop {
                if let Ok(client) = File::open(path) {
                    break client;
                }
                std::thread::yield_now();
            };
            let pipe = server.join().unwrap();

            let bytes = SensorData {
                cpu_temperature: 25.0,
            }
            .to_le_bytes();
            pipe.write_all(&bytes).unwrap();

            assert_eq!(sample(&mut client), 25.0);
        });
    }

    #[test]
    fn idle_service_waits_one_interval_then_stops() {
        let (_tx, rx) = mpsc::channel();
        let stopped = spawn(move || {
            let start = Instant::now();
            stream(rx, true, INTERVAL, || panic!("read without clients"));
            assert!(start.elapsed() >= INTERVAL);
        });
        stopped.recv_timeout(TIMEOUT).unwrap();
    }

    #[test]
    fn idle_console_waits_for_explicit_stop() {
        let (tx, rx) = mpsc::channel();
        let stopped = spawn(move || stream(rx, false, INTERVAL, || panic!("read without clients")));
        let result = stopped.recv_timeout(INTERVAL * 4);
        assert_eq!(result, Err(RecvTimeoutError::Timeout));
        tx.send(Event::Stop).unwrap();
        stopped.recv_timeout(TIMEOUT).unwrap();
    }

    fn start_stream<const N: usize>(
        path: &str,
        mut listener: PipeListener,
    ) -> (Sender<Event>, JoinHandle<()>, [File; N]) {
        let (tx, rx) = mpsc::channel();
        let mut clients = std::array::from_fn(|_| {
            let client = File::open(path).unwrap();
            let pipe = listener.accept().unwrap();
            tx.send(Event::Connected(pipe)).unwrap();
            client
        });
        let worker = thread::spawn(move || {
            let mut readings = 1..;
            stream(rx, true, INTERVAL, || readings.next().unwrap() as f32);
        });
        for client in &mut clients {
            assert_eq!(sample(client), 1.0);
        }
        (tx, worker, clients)
    }

    fn assert_progress<const N: usize>(clients: [&mut File; N], count: usize) {
        let mut previous = [1.0; N];
        for _ in 0..count {
            for i in 0..N {
                let next = sample(clients[i]);
                assert!(next > previous[i], "client {i} did not advance");
                previous[i] = next;
            }
        }
    }

    #[test]
    fn broadcasts_one_read_per_tick_and_stops_after_last_disconnect() {
        with_pipe(|path, listener| {
            let (_tx, worker, [first, mut second]) = start_stream(path, listener);
            drop(first);
            assert_progress([&mut second], 3);
            drop(second);
            worker.join().unwrap();
        });
    }

    #[test]
    fn stalled_client_does_not_block_delivery_or_explicit_stop() {
        with_pipe(|path, listener| {
            let (tx, worker, [_stalled, mut active]) = start_stream(path, listener);
            // Keep the first client unread past its 64-byte pipe buffer.
            assert_progress([&mut active], 32);
            tx.send(Event::Stop).unwrap();
            worker.join().unwrap();
        });
    }

    #[test]
    fn all_hundred_clients_receive_updates() {
        with_pipe(|path, listener| {
            let (tx, worker, mut clients) = start_stream::<100>(path, listener);
            assert_progress(clients.each_mut(), 32);
            tx.send(Event::Stop).unwrap();
            worker.join().unwrap();
        });
    }
}
