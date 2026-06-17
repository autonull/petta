use serde_json::Value;
use std::io::{self, Write};
use std::sync::{mpsc, Mutex, OnceLock};
use std::thread;

#[cfg(feature = "repl")]
static EDITOR: OnceLock<Mutex<rustyline::DefaultEditor>> = OnceLock::new();

static MSG_RECEIVER: OnceLock<Mutex<mpsc::Receiver<String>>> = OnceLock::new();

fn init_receiver() -> &'static Mutex<mpsc::Receiver<String>> {
    MSG_RECEIVER.get_or_init(|| {
        let (tx, rx) = mpsc::channel();

        thread::Builder::new()
            .name("cli-input-thread".into())
            .spawn(move || {
                #[cfg(feature = "repl")]
                {
                    use rustyline::error::ReadlineError;
                    let editor_mutex = EDITOR.get_or_init(|| {
                        Mutex::new(rustyline::DefaultEditor::new().expect("Failed to init rustyline editor"))
                    });
                    loop {
                        let mut rl = editor_mutex.lock().unwrap();
                        match rl.readline("OmegaClaw> ") {
                            Ok(line) => {
                                let _ = rl.add_history_entry(line.as_str());
                                if tx.send(line.trim().to_string()).is_err() {
                                    break;
                                }
                            }
                            Err(ReadlineError::Interrupted) | Err(ReadlineError::Eof) => break,
                            Err(_) => break,
                        }
                    }
                }

                #[cfg(not(feature = "repl"))]
                {
                    let stdin = io::stdin();
                    loop {
                        let mut line = String::new();
                        match stdin.read_line(&mut line) {
                            Ok(0) => break, // EOF
                            Ok(_) => {
                                if tx.send(line.trim().to_string()).is_err() {
                                    break;
                                }
                            }
                            Err(_) => break,
                        }
                    }
                }
            })
            .expect("Failed to spawn CLI input thread");

        Mutex::new(rx)
    })
}

pub fn send(params: &Value) -> Result<String, String> {
    let msg = params["msg"].as_str().unwrap_or("");
    let stdout = io::stdout();
    let mut handle = stdout.lock();
    writeln!(handle, "{}", msg).map_err(|e| format!("channel send: {}", e))?;
    handle.flush().map_err(|e| format!("channel flush: {}", e))?;
    Ok("ok".into())
}

pub fn recv() -> Result<String, String> {
    let rx_mutex = init_receiver();
    let rx = rx_mutex.lock().unwrap();

    match rx.try_recv() {
        Ok(msg) => Ok(msg),
        Err(mpsc::TryRecvError::Empty) => Ok(String::new()),
        Err(mpsc::TryRecvError::Disconnected) => Err("Channel disconnected".into()),
    }
}
