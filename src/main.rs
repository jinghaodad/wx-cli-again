mod config;
mod ipc;
mod crypto;
mod scanner;
mod daemon;
mod cli;
mod attachment;

fn main() {
    #[cfg(unix)]
    unsafe {
        // Raw database/image keys and daemon state must never be world-readable.
        libc::umask(0o077);
    }

    if std::env::var("WX_DAEMON_MODE").is_ok() {
        daemon::run();
    } else {
        cli::run();
    }
}
