// Client of `drs_train.serve`: newline-delimited JSON, one response per request.

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::sync::Mutex;
use std::time::Duration;

use crate::model_io::featurize::StateTensors;

pub struct RemoteClient {
  conn: Mutex<BufReader<UnixStream>>,
}

impl RemoteClient {
  pub fn connect(sock: &Path) -> Self {
    let stream = UnixStream::connect(sock)
      .unwrap_or_else(|e| panic!("serve: connect {}: {e}", sock.display()));
    let timeout = Some(Duration::from_secs(120));
    stream
      .set_read_timeout(timeout)
      .expect("serve: set read timeout");
    stream
      .set_write_timeout(timeout)
      .expect("serve: set write timeout");
    Self {
      conn: Mutex::new(BufReader::new(stream)),
    }
  }

  /// One logit per rule, in schema order.
  pub fn forward(&self, tensors: &StateTensors) -> Vec<f32> {
    let mut conn = self.conn.lock().unwrap();

    let mut request = serde_json::to_vec(tensors).expect("serve: serialize StateTensors");
    request.push(b'\n');
    conn
      .get_mut()
      .write_all(&request)
      .expect("serve: write request");

    let mut line = String::new();
    let n = conn.read_line(&mut line).expect("serve: read response");
    assert!(n > 0, "serve: server closed the connection");
    serde_json::from_str(&line).expect("serve: parse response logits")
  }
}
