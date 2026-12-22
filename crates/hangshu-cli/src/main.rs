//! The `hangshu` command.

mod args;
mod output;
mod run;

use std::{io, process::ExitCode};

use clap::Parser;

#[cfg(target_env = "musl")]
#[global_allocator]
static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn main() -> ExitCode {
    match run::run(&args::Args::parse()) {
        Ok(clean) => ExitCode::from(u8::from(!clean)),
        // Whoever was reading has seen enough.
        Err(run::Error::Io(error)) if error.kind() == io::ErrorKind::BrokenPipe => {
            ExitCode::SUCCESS
        }
        Err(run::Error::Io(error)) => {
            eprintln!("hangshu: {error}");
            ExitCode::FAILURE
        }
        Err(run::Error::Usage(message)) => {
            eprintln!("hangshu: {message}");
            ExitCode::from(2)
        }
    }
}
