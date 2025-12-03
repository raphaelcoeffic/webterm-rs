use std::io::{Read, Write};

use anyhow::Result;
use portable_pty::{CommandBuilder, MasterPty, PtySize, native_pty_system};
use tokio::{sync::mpsc, task};

#[derive(serde::Deserialize)]
struct ResizeMessage {
    r#type: String,
    cols: u16,
    rows: u16,
}

type TerminalReader = Box<dyn Read + Send>;
type TerminalWriter = Box<dyn Write + Send>;
type TerminalPair = (TerminalReader, TerminalWriter);

pub struct Terminal {
    master: Box<dyn MasterPty + Send>,
}

impl Terminal {
    pub fn new(cmd: &str) -> Result<Self> {
        // Create PTY
        let pty_system = native_pty_system();
        let pair = pty_system.openpty(PtySize {
            rows: 24,
            cols: 80,
            pixel_width: 0,
            pixel_height: 0,
        })?;

        // Spawn shell
        let cmd = CommandBuilder::new(cmd);
        let _child = pair.slave.spawn_command(cmd)?;
        drop(pair.slave);

        Ok(Terminal {
            master: pair.master,
        })
    }

    pub fn split(&self) -> Result<TerminalPair> {
        let reader = self.master.try_clone_reader()?;
        let writer = self.master.take_writer()?;
        Ok((reader, writer))
    }

    pub fn handle_resize_msg(&self, msg: &[u8]) -> Result<bool> {
        let resize_msg = serde_json::from_slice::<ResizeMessage>(msg);
        let handled = if let Ok(resize_msg) = resize_msg
            && resize_msg.r#type == "resize"
        {
            self.resize(resize_msg.rows, resize_msg.cols)?;
            true
        } else {
            false
        };
        Ok(handled)
    }

    fn resize(&self, rows: u16, cols: u16) -> Result<()> {
        let size = PtySize {
            rows,
            cols,
            pixel_width: 0,
            pixel_height: 0,
        };
        self.master.resize(size)
    }
}

pub struct AsyncTerminal {
    send: mpsc::Sender<Vec<u8>>,
    recv: mpsc::Receiver<Vec<u8>>,
}

impl AsyncTerminal {
    pub async fn new(cmd: &str) -> Result<Self> {
        let cmd = cmd.to_owned();
        let res: Result<(Terminal, TerminalReader, TerminalWriter)> =
            task::spawn_blocking(move || {
                let pty = Terminal::new(&cmd)?;
                let (reader, writer) = pty.split()?;
                Ok((pty, reader, writer))
            })
            .await?;
        let (pty, mut reader, mut writer) = res?;

        let (recv_tx, recv) = mpsc::channel(16);
        task::spawn_blocking(move || {
            let mut buf = [0u8; 1024];
            while let Ok(n) = reader.read(&mut buf) {
                if n == 0 || recv_tx.blocking_send(buf[..n].into()).is_err() {
                    break;
                }
            }
        });

        let (send, mut send_rx) = mpsc::channel::<Vec<u8>>(16);
        task::spawn_blocking(move || {
            while let Some(data) = send_rx.blocking_recv() {
                if let Ok(handled) = pty.handle_resize_msg(data.as_slice()) {
                    if handled {
                        continue;
                    } else if writer.write_all(data.as_slice()).is_err() {
                        break;
                    }
                }
            }
        });

        Ok(AsyncTerminal { send, recv })
    }

    pub fn split(self) -> (mpsc::Sender<Vec<u8>>, mpsc::Receiver<Vec<u8>>) {
        (self.send, self.recv)
    }
}
