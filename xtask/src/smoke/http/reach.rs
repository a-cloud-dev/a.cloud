use super::{Client, Reply, cookie_header, inertia_headers};
use crate::error::{Error, Result};
use std::io::Read;
use std::time::Duration;

impl Client {
    pub fn always(mut self, name: &str, value: &str) -> Self {
        self.always.push((name.to_owned(), value.to_owned()));
        self
    }

    pub fn waiting_at_most(mut self, longest: Duration) -> Self {
        let config = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .max_redirects(0)
            .timeout_global(Some(longest))
            .build();
        self.agent = ureq::Agent::new_with_config(config);
        self
    }

    pub fn elsewhere(&self, base: &str) -> Self {
        Self {
            base: base.trim_end_matches('/').to_owned(),
            ..self.clone()
        }
    }

    pub fn part(&mut self, path: &str, component: &str, props: &str) -> Result<Reply> {
        let version = self.version.clone();
        let mut headers = inertia_headers(&version);
        headers.push(("X-Inertia-Partial-Component", component));
        headers.push(("X-Inertia-Partial-Data", props));
        self.send("GET", path, &headers, Vec::new())
    }

    pub fn call(&mut self, method: &str, path: &str, body: &serde_json::Value) -> Result<Reply> {
        let version = self.version.clone();
        let xsrf = self.xsrf();
        let mut headers = inertia_headers(&version);
        headers.push(("X-Plugin-Call", "1"));
        headers.push(("Content-Type", "application/json"));
        headers.push(("X-XSRF-TOKEN", &xsrf));
        self.send(method, path, &headers, body.to_string().into_bytes())
    }

    pub fn stream(&self, path: &str) -> Result<impl Read + Send + 'static> {
        let config = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .max_redirects(0)
            .build();
        let url = format!("{}{path}", self.base);
        let mut request = ureq::Agent::new_with_config(config)
            .get(&url)
            .header("Accept", "text/event-stream")
            .header("Cookie", cookie_header(&self.cookies));
        for (name, value) in &self.always {
            request = request.header(name, value);
        }
        let response = request
            .call()
            .map_err(|e| Error::new(format!("GET {url}: {e}")))?;
        if response.status().as_u16() != 200 {
            return Err(Error::new(format!(
                "GET {url} answered {}, a stream was expected",
                response.status()
            )));
        }
        Ok(response.into_body().into_reader())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;
    use std::thread::JoinHandle;

    fn listen(times: usize) -> (String, JoinHandle<Vec<Vec<String>>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let asked = std::thread::spawn(move || {
            (0..times)
                .map(|_| {
                    let (mut stream, _) = listener.accept().unwrap();
                    let lines = BufReader::new(stream.try_clone().unwrap())
                        .lines()
                        .map_while(std::result::Result::ok)
                        .take_while(|line| !line.is_empty())
                        .map(|line| line.to_lowercase())
                        .collect();
                    stream
                        .write_all(
                            b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                        )
                        .unwrap();
                    lines
                })
                .collect()
        });
        (address, asked)
    }

    #[test]
    fn every_way_of_asking_names_the_wanted_host_once() {
        let (address, asked) = listen(3);
        let mut client = Client::new(&address)
            .always("Host", "localhost:18100")
            .always("X-Forwarded-For", "198.18.0.7");

        client.send("GET", "/up", &[], Vec::new()).unwrap();
        client.send("PROPFIND", "/dav", &[], Vec::new()).unwrap();
        client.stream("/news").unwrap();

        for lines in asked.join().unwrap() {
            let hosts: Vec<_> = lines
                .iter()
                .filter(|line| line.starts_with("host:"))
                .collect();
            assert_eq!(hosts, ["host: localhost:18100"], "{lines:?}");
            assert!(lines.contains(&"x-forwarded-for: 198.18.0.7".to_owned()));
        }
    }
}
