//! The HTTP server under a page that opens all its connections at once, as browsers do.
//! `vendor/tiny_http` differs from the released one in the line this test is about.
use std::{
    io::{Read, Write},
    net::{Shutdown, TcpStream},
    sync::Arc,
    thread,
    time::Duration,
};
use tiny_http::{Response, Server};

#[test]
fn every_connection_of_a_burst_gets_its_answer() {
    // A new server has four threads at rest. So does one after a quiet time.
    for burst in 0..60 {
        let server = Arc::new(Server::http("127.0.0.1:0").unwrap());
        let host = server.clone();
        let answers = thread::spawn(move || {
            for request in host.incoming_requests() {
                request.respond(Response::from_string("here")).unwrap()
            }
        });
        let to = server.server_addr().to_ip().unwrap();
        // They all stay open, so no thread comes free for one that was forgotten.
        let mut open: Vec<_> = (0..8).map(|_| TcpStream::connect(to).unwrap()).collect();
        for line in &mut open {
            line.write_all(b"GET / HTTP/1.1\r\nHost: test\r\n\r\n")
                .unwrap()
        }
        for (k, line) in open.iter_mut().enumerate() {
            line.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
            let answer = line.read(&mut [0; 256]);
            assert!(
                answer.is_ok_and(|n| n > 0),
                "Connection {k} of burst {burst} waits for ever"
            )
        }
        for line in open {
            line.shutdown(Shutdown::Both).unwrap()
        }
        server.unblock();
        answers.join().unwrap()
    }
}
