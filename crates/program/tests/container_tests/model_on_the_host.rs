use std::io;
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::thread;

use crate::fake_server::FakeServer;
use crate::ollama_server::{ollama_server, transactions};
use crate::printed_rows::read_rows;

pub(crate) struct ModelOnTheHost {
    server: FakeServer,
    port: u16,
}

impl ModelOnTheHost {
    pub(crate) fn start() -> Self {
        let server = ollama_server(|page| transactions(&read_rows(page)));
        let address = server.address();
        let address = address.strip_prefix("http://").unwrap().parse().unwrap();
        let port = open_to_containers(address);
        Self { server, port }
    }

    pub(crate) fn settings(&self) -> String {
        format!(
            "ai = \"local\"\n\n[ai.local]\naddress = \"http://host.docker.internal:{}\"\n\
            model = \"synthetic\"\n",
            self.port
        )
    }

    pub(crate) fn pages_read(&self) -> usize {
        let received = self.server.received();
        let pages = received
            .iter()
            .filter(|request| request.path == "/api/chat");
        pages.count()
    }
}

fn open_to_containers(server: SocketAddr) -> u16 {
    let listener = TcpListener::bind((Ipv4Addr::UNSPECIFIED, 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    thread::spawn(move || {
        for container in listener.incoming() {
            let container = container.unwrap();
            let server = TcpStream::connect(server).unwrap();
            let directions = [
                (container.try_clone().unwrap(), server.try_clone().unwrap()),
                (server, container),
            ];
            for (from, to) in directions {
                thread::spawn(move || pass_on(from, to));
            }
        }
    });
    port
}

fn pass_on(mut from: TcpStream, mut to: TcpStream) {
    drop(io::copy(&mut from, &mut to));
    drop(to.shutdown(std::net::Shutdown::Write));
}
