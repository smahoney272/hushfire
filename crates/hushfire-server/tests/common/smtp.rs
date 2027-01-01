//! A small SMTP server that keeps what it's sent, and refuses an address starting `refused@` in the
//! words that real ones do.

#![allow(
    clippy::unwrap_used,
    reason = "test helpers panic on setup failures, like the tests that call them"
)]

use tokio::io::{AsyncBufReadExt as _, AsyncWriteExt as _, BufReader};
use tokio::net::TcpListener;
use tokio::sync::mpsc;

/// An SMTP server at a port, and each message it's sent, whole. One that isn't `polite` takes
/// connections and never says anything.
pub(crate) async fn smtp(polite: bool) -> (u16, mpsc::UnboundedReceiver<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let (keep, kept) = mpsc::unbounded_channel();
    tokio::spawn(async move {
        let mut open = Vec::new();
        while let Ok((mut socket, _)) = listener.accept().await {
            if !polite {
                open.push(socket);
                continue;
            }
            let keep = keep.clone();
            tokio::spawn(async move {
                let (reader, mut writer) = socket.split();
                let mut lines = BufReader::new(reader).lines();
                writer.write_all(b"220 test\r\n").await.unwrap();
                while let Ok(Some(line)) = lines.next_line().await {
                    let answer = if line == "DATA" {
                        writer.write_all(b"354 go on\r\n").await.unwrap();
                        let mut message = String::new();
                        while let Ok(Some(line)) = lines.next_line().await {
                            if line == "." {
                                break;
                            }
                            message.push_str(&line);
                            message.push('\n');
                        }
                        keep.send(message).unwrap();
                        "250 kept\r\n".to_owned()
                    } else if line == "QUIT" {
                        "221 bye\r\n".to_owned()
                    } else if line.contains("refused@") {
                        let (_, address) = line.split_once('<').unwrap();
                        let (address, _) = address.split_once('>').unwrap();
                        format!("550 5.1.1 <{address}>: no such person\r\n")
                    } else {
                        "250 fine\r\n".to_owned()
                    };
                    writer.write_all(answer.as_bytes()).await.unwrap();
                }
            });
        }
    });
    (port, kept)
}
