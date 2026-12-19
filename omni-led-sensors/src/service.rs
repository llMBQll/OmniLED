use std::time::Duration;
use std::{process, thread};
use windows_services::{Command, Service, State};

use crate::pipe::Pipe;
use crate::reader::Reader;

const INTERVAL: Duration = Duration::from_secs(2);

pub fn run() {
    let result = Service::new()
        /* .can_stop() TODO support stopping */
        .can_fallback(|_| {
            // Fallback function for development purposes.
            // Read line is needed, otherwise it would exit the program immediately.

            println!("Running omni-led-sensors, press Enter to stop");
            let _ = std::io::stdin().read_line(&mut String::new());
        })
        .run(|service, command| {
            if let Command::Start = command {
                let service =
                    (!service.handle().is_null()).then_some(service as *const Service as usize);
                thread::spawn(move || serve(service));
            }
            // TODO handle stopping
        });

    if let Err(error) = result {
        eprintln!("{}", error);
        process::exit(1);
    }
}

fn serve(service: Option<usize>) {
    match Pipe::create() {
        Ok(pipe) => {
            let reader = Reader::load()
                .map_err(|error| eprintln!("Could not load the reader: {error}"))
                .ok();

            loop {
                if let Err(error) = pipe.connect() {
                    eprintln!("Could not accept a client: {error}");
                    break;
                }
                session(&pipe, reader.as_ref());
                pipe.disconnect();

                if service.is_some() {
                    break;
                }
            }
        }
        Err(error) => eprintln!("Could not create the pipe: {error}"),
    }

    if let Some(address) = service {
        let service = unsafe { &*(address as *const Service) };
        service.set_state(State::StopPending);
        service.set_state(State::Stopped);
    }
}

fn session(pipe: &Pipe, reader: Option<&Reader>) {
    loop {
        let value = reader.map_or(f32::NAN, Reader::read);
        if pipe.write_all(&value.to_le_bytes()).is_err() {
            return;
        }
        thread::sleep(INTERVAL);
    }
}
