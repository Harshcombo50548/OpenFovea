use std::path::{Path, PathBuf};
use std::{fs, io};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    Network,
    WritesFile,
    WritesPicture,
    StartsProgram,
    HidesCalls,
    CannotRead,
}

use Reason::{CannotRead, HidesCalls, Network, StartsProgram, WritesFile, WritesPicture};

const RUST: &[(&str, Reason)] = &[
    ("std::net", Network),
    ("TcpStream", Network),
    ("TcpListener", Network),
    ("UdpSocket", Network),
    ("ToSocketAddrs", Network),
    ("WinSock", Network),
    ("WinHttp", Network),
    ("WinInet", Network),
    ("Networking::", Network),
    ("Web::Http", Network),
    ("File::create", WritesFile),
    ("File>::create", WritesFile),
    ("File::options", WritesFile),
    ("OpenOptions", WritesFile),
    ("fs::write", WritesFile),
    ("fs::copy", WritesFile),
    ("fs::hard_link", WritesFile),
    ("CreateFileA", WritesFile),
    ("CreateFileW", WritesFile),
    ("CreateFile2", WritesFile),
    ("CreateFileMapping", WritesFile),
    ("MFCreateFile", WritesFile),
    ("StorageFile", WritesFile),
    ("FileIO::", WritesFile),
    ("PathIO::", WritesFile),
    ("FileRandomAccessStream", WritesFile),
    ("MediaCapture", WritesPicture),
    ("MediaTranscoder", WritesPicture),
    ("SinkWriter", WritesPicture),
    ("BitmapEncoder", WritesPicture),
    ("CreateEncoder", WritesPicture),
    ("imwrite", WritesPicture),
    ("save_buffer", WritesPicture),
    ("Command::new", StartsProgram),
    ("CreateProcess", StartsProgram),
    ("ShellExecute", StartsProgram),
    ("fs::{", HidesCalls),
    ("fs::*", HidesCalls),
    ("fs as ", HidesCalls),
    ("File as ", HidesCalls),
    ("net::{", HidesCalls),
    ("Command as ", HidesCalls),
    ("process::*", HidesCalls),
];

const ANDROID: &[(&str, Reason)] = &[
    ("java.net", Network),
    ("javax.net", Network),
    ("android.net", Network),
    ("okhttp", Network),
    ("Socket", Network),
    ("URLConnection", Network),
    ("openConnection", Network),
    ("HttpClient", Network),
    ("DatagramChannel", Network),
    ("WebView", Network),
    ("FileOutputStream", WritesFile),
    ("FileWriter", WritesFile),
    ("RandomAccessFile", WritesFile),
    ("PrintWriter", WritesFile),
    ("PrintStream(", WritesFile),
    ("Files.", WritesFile),
    ("FileChannel", WritesFile),
    ("openFileOutput", WritesFile),
    ("openOutputStream", WritesFile),
    ("createTempFile", WritesFile),
    ("writeBytes", WritesFile),
    ("writeText", WritesFile),
    ("appendBytes", WritesFile),
    ("appendText", WritesFile),
    ("writer(", WritesFile),
    ("bufferedWriter(", WritesFile),
    ("printWriter(", WritesFile),
    ("copyTo(", WritesFile),
    ("outputStream(", WritesFile),
    ("ContentResolver", WritesFile),
    ("MediaStore", WritesPicture),
    ("MediaRecorder", WritesPicture),
    ("MediaMuxer", WritesPicture),
    ("MediaCodec", WritesPicture),
    ("DngCreator", WritesPicture),
    (".compress(", WritesPicture),
    ("compressToJpeg", WritesPicture),
    ("ImageFormat.JPEG", WritesPicture),
    ("Runtime.getRuntime", StartsProgram),
    ("ProcessBuilder", StartsProgram),
];

const LANGUAGES_WITHOUT_A_LIST: &[&str] = &["c", "cc", "cpp", "cxx", "h", "hpp"];

const GIT_IGNORED_BUILD_OUTPUT: &[&str] = &["build", ".gradle"];

const ALLOWED: &[(&str, Reason, &str)] = &[];

#[derive(Debug, PartialEq, Eq)]
pub struct Finding {
    pub file: String,
    pub line: usize,
    pub text: &'static str,
    pub reason: Reason,
}

pub fn check_source(file: &str, source: &str) -> Vec<Finding> {
    let names = match file.rsplit_once('.') {
        Some((_, "rs")) => RUST,
        Some((_, "java" | "kt")) => ANDROID,
        Some((_, extension)) => {
            let refused = LANGUAGES_WITHOUT_A_LIST
                .iter()
                .find(|&&known| known == extension);
            return refused
                .map(|&text| Finding {
                    file: file.to_owned(),
                    line: 1,
                    text,
                    reason: CannotRead,
                })
                .into_iter()
                .collect();
        }
        None => return Vec::new(),
    };
    let allowed = |reason| {
        ALLOWED
            .iter()
            .any(|&(name, what, _)| name == file && what == reason)
    };
    let mut findings = Vec::new();
    for (index, line) in source.lines().enumerate() {
        for &(text, reason) in names {
            if line.contains(text) && !allowed(reason) {
                findings.push(Finding {
                    file: file.to_owned(),
                    line: index + 1,
                    text,
                    reason,
                });
            }
        }
    }
    findings
}

pub fn source_files(root: &Path) -> io::Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    collect_sources(&root.join("crates"), &[], &mut files)?;
    collect_sources(&root.join("phone"), GIT_IGNORED_BUILD_OUTPUT, &mut files)?;
    Ok(files)
}

pub fn check_repo(root: &Path) -> io::Result<(usize, Vec<Finding>)> {
    let mut findings = Vec::new();
    let mut checked = 0;
    for path in source_files(root)? {
        let relative = path.strip_prefix(root).unwrap_or(&path);
        let name = relative.to_string_lossy().replace('\\', "/");
        if name.starts_with("crates/privacy-check/") {
            continue;
        }
        findings.extend(check_source(&name, &fs::read_to_string(&path)?));
        checked += 1;
    }
    Ok((checked, findings))
}

fn collect_sources(folder: &Path, skip: &[&str], files: &mut Vec<PathBuf>) -> io::Result<()> {
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let path = entry.path();
        if path.is_dir() {
            if !skip.iter().any(|&name| entry.file_name() == name) {
                collect_sources(&path, skip, files)?;
            }
        } else if path
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| {
                matches!(ext, "rs" | "java" | "kt") || LANGUAGES_WITHOUT_A_LIST.contains(&ext)
            })
        {
            files.push(path);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reasons(file: &str, code: &str) -> Vec<Reason> {
        check_source(file, code)
            .into_iter()
            .map(|finding| finding.reason)
            .collect()
    }

    #[test]
    fn finds_forbidden_rust() {
        for (code, reason) in [
            ("use std::net::IpAddr;", Network),
            ("fn f(a: impl ToSocketAddrs) {}", Network),
            ("fs::write(path, pixels)", WritesFile),
            ("File::create(path)", WritesFile),
            ("CreateFile2(name)", WritesFile),
            ("factory.CreateEncoder(&format)", WritesPicture),
            ("Command::new(\"ffmpeg\")", StartsProgram),
            ("use std::fs::{create_dir_all, write};", HidesCalls),
            ("use std::fs as disk;", HidesCalls),
            ("use std::fs::File as F;", HidesCalls),
            ("<File>::create(path)", WritesFile),
            ("MFCreateFile(mode, name)", WritesFile),
            ("StorageFile::GetFileFromPathAsync(path)", WritesFile),
            ("FileIO::WriteBytesAsync(file, bytes)", WritesFile),
            ("PathIO::WriteBytesAsync(path, bytes)", WritesFile),
            ("FileRandomAccessStream::OpenAsync(path)", WritesFile),
            ("MediaCapture::new()", WritesPicture),
            ("MediaTranscoder::new()", WritesPicture),
        ] {
            assert_eq!(
                reasons("crates/vision/src/lib.rs", code),
                [reason],
                "{code}"
            );
        }
    }

    #[test]
    fn finds_forbidden_android_code() {
        for (code, reason) in [
            ("val s = Socket(host, 80)", Network),
            ("url.openConnection()", Network),
            ("FileOutputStream(file)", WritesFile),
            ("Files.write(path, bytes)", WritesFile),
            ("Files.readAllBytes(path)", WritesFile),
            ("file.appendBytes(crop)", WritesFile),
            ("file.appendText(line)", WritesFile),
            ("file.writer().use { }", WritesFile),
            ("file.bufferedWriter().use { }", WritesFile),
            ("file.printWriter().use { }", WritesFile),
            ("file.copyTo(other)", WritesFile),
            ("PrintStream(\"out.raw\")", WritesFile),
            ("DatagramChannel.open()", Network),
            ("bitmap.compress(format, 90, out)", WritesPicture),
            ("val r = MediaRecorder()", WritesPicture),
            ("ProcessBuilder(\"sh\")", StartsProgram),
        ] {
            assert_eq!(reasons("phone/src/Main.kt", code), [reason], "{code}");
            assert_eq!(reasons("phone/src/Main.java", code), [reason], "{code}");
        }
    }

    #[test]
    fn refuses_code_it_cannot_read() {
        assert_eq!(reasons("phone/jni/eyes.cpp", "int x;"), [CannotRead]);
        assert_eq!(reasons("phone/README.md", "int x;"), []);
    }

    #[test]
    fn reports_the_line() {
        let found = check_source("crates/app/src/main.rs", "\n\nfs::copy(a, b);\n");
        assert_eq!(found[0].line, 3);
    }

    #[test]
    fn leaves_normal_code_alone() {
        let rust = "let model = fs::read(path)?;\nlet net = Network::load(&model);";
        assert_eq!(reasons("crates/vision/src/lib.rs", rust), []);
        let kotlin = "val reader = ImageReader.newInstance(w, h, YUV_420_888, 2)";
        assert_eq!(reasons("phone/src/Main.kt", kotlin), []);
        let numbers_to_stdout = "val t = File(path).readText()\nSystem.out.println(t)";
        assert_eq!(reasons("phone/src/Main.kt", numbers_to_stdout), []);
    }
}
