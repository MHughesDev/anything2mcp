//! Test equipment for this crate's launch tests, never part of the product:
//! a program that stops as a browser does when it cannot make its sandbox.
//! It writes, to the file its `--log-file=` argument names, the line such a
//! browser writes, and the line in `STOP_LINE_FOR_TESTS` when that is set,
//! and exits without answering over its pipe.
//!
//! With `STOP_ORDER_FOR_TESTS=read_end_closed_first`, on Linux and macOS, it
//! closes the end of its pipe it reads from (descriptor 3) once it has
//! written its log, then sends one byte on the end it writes to (descriptor
//! 4) and waits to be stopped. A launch that waits for that byte writes its
//! first request to a pipe nobody reads, so the write fails, every time.
//!
//! With `STOP_ORDER_FOR_TESTS=silent` it writes its log and then waits to
//! be stopped, answering nothing and holding its pipe open, as a browser
//! that goes silent while it starts. With `answer_then_silent`, on Linux
//! and macOS, it answers the engine's first two requests as a browser does
//! (its version, and a context of its own), writes one more line to its log
//! once it has answered, and then goes silent the same way (decision 0556).

use std::io::Write as _;

const SANDBOX: &str = "[10:10:1125/023650.374426:FATAL:content/browser/zygote_host/zygote_host_impl_linux.cc:242] Zygote process exited prematurely with exit code 82 (setuid sandbox: failed to move to new namespaces)";

fn main() -> std::process::ExitCode {
    let Some(log) = std::env::args_os().find_map(|argument| {
        argument
            .to_str()
            .and_then(|text| text.strip_prefix("--log-file="))
            .map(std::path::PathBuf::from)
    }) else {
        return std::process::ExitCode::from(2);
    };
    let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(log)
    else {
        return std::process::ExitCode::from(3);
    };
    let mut text = format!("{SANDBOX}\n");
    if let Ok(line) = std::env::var("STOP_LINE_FOR_TESTS") {
        text.push_str(&format!("[10:10:1125/023650.4:ERROR:a/b.cc:1] {line}\n"));
    }
    if file.write_all(text.as_bytes()).is_err() {
        return std::process::ExitCode::from(4);
    }
    match std::env::var("STOP_ORDER_FOR_TESTS").as_deref() {
        Ok("read_end_closed_first") => read_end_closed_first(),
        Ok("silent") => silent(),
        Ok("answer_then_silent") => answer_then_silent(&mut file),
        _ => std::process::ExitCode::from(1),
    }
}

/// The line a browser that answered writes before it goes silent.
#[cfg(unix)]
const AFTER_ANSWER: &str = "[10:10:1212/052201.5:ERROR:a/b.cc:2] it went silent after it answered";

/// Answers nothing and waits to be stopped, its pipe open: the descriptors
/// or handles the launch placed stay this program's until it is stopped.
fn silent() -> std::process::ExitCode {
    loop {
        std::thread::park();
    }
}

/// Answers the engine's first two requests, writes [`AFTER_ANSWER`] to its
/// log, and goes silent.
#[cfg(unix)]
fn answer_then_silent(log: &mut std::fs::File) -> std::process::ExitCode {
    use std::io::Read as _;
    use std::os::fd::FromRawFd as _;
    #[allow(
        unsafe_code,
        reason = "taking the descriptors the launch placed has no safe form"
    )]
    // SAFETY: descriptors 3 and 4 are the two pipe ends the launch placed
    // on this program before it started, open and owned by nothing else in
    // this program; each is taken once, so each has one owner.
    let (mut requests, mut replies) =
        unsafe { (std::fs::File::from_raw_fd(3), std::fs::File::from_raw_fd(4)) };
    let mut message = Vec::new();
    let mut answered = 0;
    while answered < 2 {
        let mut byte = [0_u8; 1];
        if !matches!(requests.read(&mut byte), Ok(1)) {
            return std::process::ExitCode::from(7);
        }
        // A message is JSON ended by one NUL byte.
        if byte[0] != 0 {
            message.push(byte[0]);
            continue;
        }
        let Ok(request) = serde_json::from_slice::<serde_json::Value>(&message) else {
            return std::process::ExitCode::from(8);
        };
        message.clear();
        let result = match request["method"].as_str() {
            Some("Browser.getVersion") => {
                serde_json::json!({"protocolVersion": "1.3", "product": "Stand/1.0"})
            }
            Some("Target.createBrowserContext") => {
                serde_json::json!({"browserContextId": "stand-context"})
            }
            _ => return std::process::ExitCode::from(9),
        };
        let mut reply = serde_json::json!({"id": request["id"], "result": result})
            .to_string()
            .into_bytes();
        reply.push(0);
        if replies.write_all(&reply).is_err() {
            return std::process::ExitCode::from(10);
        }
        answered += 1;
    }
    if log
        .write_all(format!("{AFTER_ANSWER}\n").as_bytes())
        .is_err()
    {
        return std::process::ExitCode::from(11);
    }
    // Both ends stay open, held here, while it answers nothing more.
    let _held = (requests, replies);
    silent()
}

#[cfg(not(unix))]
fn answer_then_silent(_log: &mut std::fs::File) -> std::process::ExitCode {
    std::process::ExitCode::from(6)
}

/// Closes the pipe's end this program reads from, says so on the end it
/// writes to, and waits to be stopped, holding that end open so that the
/// engine never reads the pipe's end before its write fails.
#[cfg(unix)]
fn read_end_closed_first() -> std::process::ExitCode {
    let said = *b"1";
    #[allow(
        unsafe_code,
        reason = "closing and writing to the descriptors the launch placed has no safe form"
    )]
    // SAFETY: descriptors 3 and 4 are the two pipe ends the launch placed
    // on this program before it started; nothing else in this program owns
    // or uses them, so closing 3 leaves no handle dangling, and the write
    // reads one byte from a live local buffer of that length.
    let (closed, written) = unsafe {
        (
            libc::close(3),
            libc::write(4, said.as_ptr().cast(), said.len()),
        )
    };
    if closed != 0 || written != 1 {
        return std::process::ExitCode::from(5);
    }
    loop {
        std::thread::park();
    }
}

#[cfg(not(unix))]
fn read_end_closed_first() -> std::process::ExitCode {
    std::process::ExitCode::from(6)
}
