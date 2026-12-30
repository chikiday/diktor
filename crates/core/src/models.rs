//! Файлы моделей: встроенная лежит в приложении, остальные скачиваются по одной.

use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

use flate2::read::GzDecoder;
use sha2::{Digest, Sha256};
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};

use crate::catalog::{self, Model};

/// Содержимое одинаковое; второй адрес нужен, когда первый недоступен. Обе ссылки ведут на неизменную версию.
const MIRRORS: [&str; 2] = [
    "https://raw.githubusercontent.com/dkaraush/tinyasr/c2e03f26442ab2e4b9e14c3919a85eede2f86d84/models/",
    "https://huggingface.co/TelegramMessenger/TinyASR/resolve/0b8ad96c026b90e3d47e20fa2b3d7b0c87a68239/models/",
];
/// Столько ждём соединения и начала ответа.
const TIMEOUT: Duration = Duration::from_secs(20);

#[derive(Debug)]
pub enum Failure {
    Cancelled,
    Network(String),
    /// Файл не совпал с контрольной суммой.
    Damaged,
    Disk(io::Error),
}

pub struct Models {
    pub bundled: PathBuf,
    pub downloaded: PathBuf,
}

impl Models {
    pub fn vad(&self) -> PathBuf {
        self.bundled.join("silero_vad.onnx")
    }

    pub fn is_bundled(&self, model: &Model) -> bool {
        self.bundled.join(model.file).is_file()
    }

    /// Где лежит модель, если она уже есть на компьютере.
    pub fn path(&self, model: &Model) -> Option<PathBuf> {
        [&self.bundled, &self.downloaded].map(|dir| dir.join(model.file)).into_iter().find(|p| p.is_file())
    }

    /// `progress` получает число скачанных байт.
    pub fn download(&self, model: &Model, cancel: &AtomicBool, progress: impl FnMut(u64)) -> Result<(), Failure> {
        let urls = MIRRORS.map(|m| format!("{m}{}.gz", model.file));
        fetch(&urls, model, &self.downloaded.join(model.file), cancel, progress)
    }

    /// Удаляет скачанные модели, в которых нет ни одного из этих языков.
    pub fn remove_unused(&self, languages: &[String]) -> io::Result<()> {
        for model in catalog::MODELS {
            let path = self.downloaded.join(model.file);
            if path.is_file() && !model.languages.iter().any(|l| languages.iter().any(|c| c == l.code)) {
                fs::remove_file(path)?;
            }
        }
        Ok(())
    }
}

fn fetch(urls: &[String], model: &Model, to: &Path, cancel: &AtomicBool, mut progress: impl FnMut(u64)) -> Result<(), Failure> {
    // отменённая загрузка может ещё дожидаться сети, поэтому у каждой свой временный файл
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let part = to.with_extension(format!("part{}", NEXT.fetch_add(1, Ordering::Relaxed)));
    let mut result = Err(Failure::Network("нет адреса".into()));
    for url in urls {
        result = fetch_one(url, model, &part, cancel, &mut progress);
        match result {
            Err(Failure::Network(_) | Failure::Damaged) => continue,
            _ => break,
        }
    }
    let result = result.and_then(|()| fs::rename(&part, to).map_err(Failure::Disk));
    if result.is_err() {
        let _ = fs::remove_file(&part);
    }
    result
}

fn fetch_one(url: &str, model: &Model, part: &Path, cancel: &AtomicBool, progress: &mut impl FnMut(u64)) -> Result<(), Failure> {
    let network = |e: &dyn std::fmt::Display| Failure::Network(e.to_string());
    if let Some(dir) = part.parent() {
        fs::create_dir_all(dir).map_err(Failure::Disk)?;
    }
    let mut file = File::create(part).map_err(Failure::Disk)?;

    let tls = TlsConfig::builder().provider(TlsProvider::NativeTls).root_certs(RootCerts::PlatformVerifier).build();
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .tls_config(tls)
        .timeout_resolve(Some(TIMEOUT))
        .timeout_connect(Some(TIMEOUT))
        .timeout_recv_response(Some(TIMEOUT))
        .timeout_recv_body(Some(Duration::from_secs(1800)))
        .build()
        .into();
    let response = agent.get(url).call().map_err(|e| network(&e))?;
    let source = Counted { inner: response.into_body().into_reader(), read: 0, cancel, progress };

    // лишний байт выдаст файл больше ожидаемого, а бесконечный поток не займёт весь диск
    let mut unpacked = GzDecoder::new(source).take(model.size + 1);
    let (mut hash, mut size) = (Sha256::new(), 0);
    let mut buffer = vec![0; 128 * 1024];
    loop {
        let n = match unpacked.read(&mut buffer) {
            Ok(0) => break,
            Ok(n) => n,
            Err(_) if cancel.load(Ordering::Relaxed) => return Err(Failure::Cancelled),
            Err(e) if matches!(e.kind(), io::ErrorKind::InvalidInput | io::ErrorKind::InvalidData) => return Err(Failure::Damaged),
            Err(e) => return Err(network(&e)),
        };
        hash.update(&buffer[..n]);
        file.write_all(&buffer[..n]).map_err(Failure::Disk)?;
        size += n as u64;
    }
    let sum: String = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
    if size != model.size || sum != model.sha256 {
        return Err(Failure::Damaged);
    }
    file.sync_all().map_err(Failure::Disk)
}

/// Считает скачанное и прерывает чтение при отмене.
struct Counted<'a, R, P> {
    inner: R,
    read: u64,
    cancel: &'a AtomicBool,
    progress: &'a mut P,
}

impl<R: Read, P: FnMut(u64)> Read for Counted<'_, R, P> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        if self.cancel.load(Ordering::Relaxed) {
            return Err(io::Error::other("отменено"));
        }
        let n = self.inner.read(buffer)?;
        self.read += n as u64;
        (self.progress)(self.read);
        Ok(n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::{write::GzEncoder, Compression};
    use std::net::TcpListener;

    const BODY: &[u8] = b"model model model";

    fn model() -> Model {
        let sum: String = Sha256::digest(BODY).iter().map(|b| format!("{b:02x}")).collect();
        Model { file: "test.tzf", packed: 0, size: BODY.len() as u64, sha256: sum.leak(), languages: &[] }
    }

    fn gz(data: &[u8]) -> Vec<u8> {
        let mut e = GzEncoder::new(Vec::new(), Compression::fast());
        e.write_all(data).unwrap();
        e.finish().unwrap()
    }

    /// Сервер на один запрос.
    fn serve(status: &'static str, body: Vec<u8>) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/m.gz", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            let (mut s, _) = listener.accept().unwrap();
            let _ = s.read(&mut [0; 4096]);
            let _ = write!(s, "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
            let _ = s.write_all(&body);
        });
        url
    }

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("diktor-models-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn falls_back_when_a_mirror_is_down_or_serves_a_wrong_file() {
        let to = dir("mirrors").join("test.tzf");
        let urls = [serve("503 Busy", vec![]), serve("200 OK", gz(b"other model text!")), serve("200 OK", gz(BODY))];
        let mut seen = 0;
        fetch(&urls, &model(), &to, &AtomicBool::new(false), |n| seen = n).unwrap();
        assert_eq!(fs::read(&to).unwrap(), BODY);
        assert_eq!(seen, gz(BODY).len() as u64);
        assert_eq!(fs::read_dir(to.parent().unwrap()).unwrap().count(), 1);
    }

    #[test]
    fn leaves_nothing_behind_on_failure() {
        let to = dir("failure").join("test.tzf");
        let run = |url: String, cancel: bool| fetch(&[url], &model(), &to, &AtomicBool::new(cancel), |_| {});
        let half = gz(BODY)[..12].to_vec();
        assert!(run(serve("200 OK", half), false).is_err());
        assert!(matches!(run(serve("200 OK", b"<html>login</html>".to_vec()), false), Err(Failure::Damaged)));
        assert!(matches!(run(serve("200 OK", gz(&[7; 100_000])), false), Err(Failure::Damaged)));
        assert!(matches!(run(serve("200 OK", gz(BODY)), true), Err(Failure::Cancelled)));
        assert!(matches!(run("http://127.0.0.1:1/x".into(), false), Err(Failure::Network(_))));
        assert_eq!(fs::read_dir(to.parent().unwrap()).unwrap().count(), 0);
    }

    #[test]
    fn removes_only_models_without_chosen_languages() {
        let d = dir("unused");
        fs::create_dir_all(&d).unwrap();
        for f in ["fr-de.tzf", "pl-cs-sk.tzf"] {
            fs::write(d.join(f), "x").unwrap();
        }
        let models = Models { bundled: dir("none"), downloaded: d.clone() };
        models.remove_unused(&["ru".into(), "de".into()]).unwrap();
        assert!(d.join("fr-de.tzf").exists() && !d.join("pl-cs-sk.tzf").exists());
    }
}
