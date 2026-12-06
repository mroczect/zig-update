//! A dependency-free library for checking and managing the Zig toolchain.
//!
//! The library never invokes a shell for ordinary commands. Every program and
//! argument is passed directly to `std::process::Command`.
//!
//! ZVM's official installer is remote code. Downloading and executing it are
//! deliberately separate operations so callers can inspect the downloaded
//! script and request explicit user approval before execution.

use std::env;
use std::error::Error as StdError;
use std::ffi::OsString;
use std::fmt;
use std::fs::{self, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

const ZVM_UNIX_INSTALLER: &str = "https://www.zvm.app/install.sh";
const ZVM_WINDOWS_INSTALLER: &str = "https://www.zvm.app/install.ps1";
const MAX_INSTALLER_BYTES: u64 = 1024 * 1024;
static TEMP_SEQUENCE: AtomicU64 = AtomicU64::new(0);

pub type Result<T> = std::result::Result<T, UpdateError>;

/// The supported host families for the ZVM installer.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Platform {
    Unix,
    Windows,
    Unsupported,
}

impl Platform {
    pub const fn current() -> Self {
        if cfg!(windows) {
            Self::Windows
        } else if cfg!(unix) {
            Self::Unix
        } else {
            Self::Unsupported
        }
    }
}

/// Built-in tools that the manager knows how to inspect.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Tool {
    Zvm,
    Zig,
    Zls,
    Git,
    Curl,
    Bash,
    PowerShell,
}

impl Tool {
    pub const ALL: [Self; 7] = [
        Self::Zvm,
        Self::Zig,
        Self::Zls,
        Self::Git,
        Self::Curl,
        Self::Bash,
        Self::PowerShell,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Zvm => "zvm",
            Self::Zig => "zig",
            Self::Zls => "zls",
            Self::Git => "git",
            Self::Curl => "curl",
            Self::Bash => "bash",
            Self::PowerShell => "powershell",
        }
    }

    fn executable_name(self) -> &'static str {
        match self {
            Self::Curl if cfg!(windows) => "curl.exe",
            Self::PowerShell => "powershell.exe",
            _ => self.name(),
        }
    }
}

/// Information about one executable found on the current machine.
#[derive(Clone, Debug)]
pub struct ToolStatus {
    pub tool: Tool,
    pub path: Option<PathBuf>,
    pub version: Option<String>,
}

impl ToolStatus {
    pub fn is_installed(&self) -> bool {
        self.path.is_some()
    }
}

/// Configuration shared by all operations.
#[derive(Clone, Debug)]
pub struct Config {
    home: PathBuf,
    zvm_root: PathBuf,
    zvm_install: PathBuf,
    zig_version: String,
}

impl Config {
    /// Create a config using the current user's home directory and Zig master.
    pub fn new() -> Result<Self> {
        let home = current_home().ok_or(UpdateError::HomeDirectoryUnavailable)?;
        let zvm_root = env::var_os("ZVM_PATH")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join(".zvm"));
        let zvm_install = env::var_os("ZVM_INSTALL")
            .map(PathBuf::from)
            .unwrap_or_else(|| zvm_root.join("self"));

        Ok(Self {
            home,
            zvm_root,
            zvm_install,
            zig_version: String::from("master"),
        })
    }

    /// Override the home directory. Useful for tests and custom installations.
    pub fn with_home(mut self, home: impl Into<PathBuf>) -> Self {
        self.home = home.into();
        self.zvm_root = self.home.join(".zvm");
        self.zvm_install = self.zvm_root.join("self");
        self
    }

    /// Override the directory in which ZVM stores managed toolchains.
    pub fn with_zvm_root(mut self, root: impl Into<PathBuf>) -> Self {
        self.zvm_root = root.into();
        self.zvm_install = self.zvm_root.join("self");
        self
    }

    /// Override the directory containing the ZVM executable itself.
    pub fn with_zvm_install_dir(mut self, directory: impl Into<PathBuf>) -> Self {
        self.zvm_install = directory.into();
        self
    }

    /// Set the Zig version used by install and update operations.
    ///
    /// Accepted characters are ASCII letters, digits, `.`, `-`, `_`, and `+`.
    /// This prevents an option-like or path-like value from being passed as a
    /// version argument to ZVM.
    pub fn with_zig_version(mut self, version: impl Into<String>) -> Result<Self> {
        let version = version.into();
        validate_version(&version)?;
        self.zig_version = version;
        Ok(self)
    }

    pub fn home(&self) -> &Path {
        &self.home
    }

    pub fn zig_version(&self) -> &str {
        &self.zig_version
    }
}

/// Errors returned by the library.
#[derive(Debug)]
pub enum UpdateError {
    HomeDirectoryUnavailable,
    UnsupportedPlatform,
    InvalidVersion(String),
    InvalidCustomToolName(String),
    MissingExecutable {
        name: String,
        hint: String,
    },
    CommandStart {
        program: PathBuf,
        source: io::Error,
    },
    CommandFailed {
        program: PathBuf,
        status: Option<i32>,
    },
    Io {
        operation: &'static str,
        path: PathBuf,
        source: io::Error,
    },
    InstallerTooLarge(u64),
    InstallerNotUtf8,
    InvalidInstaller,
}

impl fmt::Display for UpdateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::HomeDirectoryUnavailable => {
                write!(f, "could not determine the current user's home directory")
            }
            Self::UnsupportedPlatform => {
                write!(f, "the current operating system is not supported")
            }
            Self::InvalidVersion(value) => write!(
                f,
                "invalid Zig version {value:?}; use letters, digits, '.', '-', '_', or '+'"
            ),
            Self::InvalidCustomToolName(name) => {
                write!(f, "invalid custom tool name {name:?}")
            }
            Self::MissingExecutable { name, hint } => {
                write!(f, "required executable '{name}' was not found. {hint}")
            }
            Self::CommandStart { program, source } => {
                write!(f, "could not start '{}': {source}", program.display())
            }
            Self::CommandFailed { program, status } => write!(
                f,
                "command '{}' failed (exit code: {:?})",
                program.display(),
                status
            ),
            Self::Io {
                operation,
                path,
                source,
            } => write!(f, "could not {operation} '{}': {source}", path.display()),
            Self::InstallerTooLarge(size) => write!(
                f,
                "downloaded installer is unexpectedly large ({size} bytes)"
            ),
            Self::InstallerNotUtf8 => write!(f, "downloaded installer is not valid UTF-8 text"),
            Self::InvalidInstaller => {
                write!(f, "downloaded file does not look like a ZVM installer")
            }
        }
    }
}

impl StdError for UpdateError {
    fn source(&self) -> Option<&(dyn StdError + 'static)> {
        match self {
            Self::CommandStart { source, .. } | Self::Io { source, .. } => Some(source),
            _ => None,
        }
    }
}

/// A prepared upstream installer. It is removed automatically when dropped.
/// Its path is exposed so the caller can inspect it before execution.
pub struct PreparedZvmInstaller {
    path: PathBuf,
}

impl PreparedZvmInstaller {
    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for PreparedZvmInstaller {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

/// Explicit acknowledgement required before executing the downloaded ZVM
/// installer. Create this value only after obtaining user approval.
#[derive(Clone, Copy, Debug)]
pub struct RemoteInstallerApproval {
    _private: (),
}

impl RemoteInstallerApproval {
    /// Acknowledge that the caller has obtained approval to execute remote code.
    pub fn user_approved_remote_code() -> Self {
        Self { _private: () }
    }
}

/// A caller-defined command-backed tool.
///
/// This is the extension point for other tools. It does not use a shell:
/// `executable` is launched directly and each argument is passed separately.
#[derive(Clone, Debug)]
pub struct CustomTool {
    name: String,
    executable: PathBuf,
    install_args: Vec<OsString>,
    update_args: Vec<OsString>,
}

impl CustomTool {
    pub fn new(
        name: impl Into<String>,
        executable: impl Into<PathBuf>,
        install_args: Vec<OsString>,
        update_args: Vec<OsString>,
    ) -> Result<Self> {
        let name = name.into();
        if name.is_empty()
            || !name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        {
            return Err(UpdateError::InvalidCustomToolName(name));
        }

        Ok(Self {
            name,
            executable: executable.into(),
            install_args,
            update_args,
        })
    }

    pub fn name(&self) -> &str {
        &self.name
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CustomAction {
    Install,
    Update,
}

/// Main library interface.
#[derive(Clone, Debug)]
pub struct Manager {
    config: Config,
}

impl Manager {
    pub fn new() -> Result<Self> {
        Ok(Self {
            config: Config::new()?,
        })
    }

    pub fn with_config(config: Config) -> Self {
        Self { config }
    }

    pub fn config(&self) -> &Config {
        &self.config
    }

    /// Inspect ZVM, Zig, ZLS, and Git without changing the system.
    pub fn doctor(&self) -> Vec<ToolStatus> {
        Tool::ALL
            .into_iter()
            .map(|tool| self.inspect(tool))
            .collect()
    }

    /// Inspect one executable using PATH and common ZVM installation paths.
    pub fn inspect(&self, tool: Tool) -> ToolStatus {
        let path = locate_tool(tool, &self.config);
        let version = path.as_deref().and_then(probe_version);

        ToolStatus {
            tool,
            path,
            version,
        }
    }

    /// Download the official ZVM installer without executing it.
    ///
    /// The caller should display `PreparedZvmInstaller::path()` and obtain
    /// explicit approval before calling `run_zvm_installer`.
    pub fn prepare_zvm_installer(&self) -> Result<PreparedZvmInstaller> {
        let platform = Platform::current();
        let (url, extension) = match platform {
            Platform::Unix => (ZVM_UNIX_INSTALLER, "sh"),
            Platform::Windows => (ZVM_WINDOWS_INSTALLER, "ps1"),
            Platform::Unsupported => return Err(UpdateError::UnsupportedPlatform),
        };

        let path = create_temp_file_path(extension)?;
        if let Err(error) = download_https(url, &path) {
            let _ = fs::remove_file(&path);
            return Err(error);
        }

        let metadata = match fs::metadata(&path) {
            Ok(metadata) => metadata,
            Err(source) => {
                let _ = fs::remove_file(&path);
                return Err(UpdateError::Io {
                    operation: "inspect downloaded installer",
                    path,
                    source,
                });
            }
        };

        if metadata.len() == 0 {
            let _ = fs::remove_file(&path);
            return Err(UpdateError::InvalidInstaller);
        }
        if metadata.len() > MAX_INSTALLER_BYTES {
            let size = metadata.len();
            let _ = fs::remove_file(&path);
            return Err(UpdateError::InstallerTooLarge(size));
        }

        let contents = fs::read_to_string(&path).map_err(|source| {
            let _ = fs::remove_file(&path);
            if source.kind() == io::ErrorKind::InvalidData {
                UpdateError::InstallerNotUtf8
            } else {
                UpdateError::Io {
                    operation: "read downloaded installer",
                    path: path.clone(),
                    source,
                }
            }
        })?;

        let looks_like_installer = contents.to_ascii_lowercase().contains("zvm");
        if !looks_like_installer {
            let _ = fs::remove_file(&path);
            return Err(UpdateError::InvalidInstaller);
        }

        Ok(PreparedZvmInstaller { path })
    }

    /// Execute a previously downloaded ZVM installer.
    ///
    /// This executes upstream code and may edit the user's shell startup or
    /// PATH configuration. The caller is responsible for obtaining consent.
    pub fn run_zvm_installer(
        &self,
        installer: PreparedZvmInstaller,
        _approval: RemoteInstallerApproval,
    ) -> Result<()> {
        match Platform::current() {
            Platform::Unix => {
                let bash = find_program("bash").ok_or_else(|| UpdateError::MissingExecutable {
                    name: String::from("bash"),
                    hint: String::from("install Bash, then run the ZVM installer again"),
                })?;
                run_checked(&bash, &[installer.path.as_os_str().to_owned()], None)?;
            }
            Platform::Windows => {
                let powershell = find_program("powershell.exe")
                    .or_else(|| find_program("powershell"))
                    .or_else(|| find_program("pwsh"))
                    .ok_or_else(|| UpdateError::MissingExecutable {
                        name: String::from("powershell.exe"),
                        hint: String::from(
                            "Windows PowerShell is required to run the ZVM installer",
                        ),
                    })?;
                run_checked(
                    &powershell,
                    &[
                        OsString::from("-NoLogo"),
                        OsString::from("-NoProfile"),
                        OsString::from("-NonInteractive"),
                        OsString::from("-ExecutionPolicy"),
                        OsString::from("Bypass"),
                        OsString::from("-File"),
                        installer.path.as_os_str().to_owned(),
                    ],
                    None,
                )?;
            }
            Platform::Unsupported => return Err(UpdateError::UnsupportedPlatform),
        }

        if locate_tool(Tool::Zvm, &self.config).is_none() {
            return Err(UpdateError::MissingExecutable {
                name: String::from("zvm"),
                hint: String::from(
                    "the installer finished, but ZVM was not found in its default location or PATH; open a new terminal and run 'zvm --version'",
                ),
            });
        }

        Ok(())
    }

    /// Install or force-reinstall Zig through ZVM.
    pub fn install_zig(&self) -> Result<()> {
        self.run_zvm_install(false)
    }

    /// Install or force-reinstall a ZLS build matched by ZVM to the configured
    /// Zig version. ZVM also installs that Zig version as part of this action.
    pub fn install_zls(&self) -> Result<()> {
        self.run_zvm_install(true)
    }

    /// Install Zig and a matching ZLS build in one ZVM operation.
    pub fn install_toolchain(&self) -> Result<()> {
        self.run_zvm_install(true)
    }

    /// Update ZVM itself.
    pub fn update_zvm(&self) -> Result<()> {
        let zvm = self.require_zvm()?;
        run_checked(&zvm, &[OsString::from("upgrade")], None)
    }

    /// Update Zig to the configured version.
    pub fn update_zig(&self) -> Result<()> {
        self.install_zig()
    }

    /// Update Zig and ZLS together to keep their versions compatible.
    pub fn update_zls(&self) -> Result<()> {
        self.install_toolchain()
    }

    /// Update ZVM, then install the configured Zig version and matching ZLS.
    pub fn update_all(&self) -> Result<()> {
        self.update_zvm()?;
        self.install_toolchain()
    }

    /// Run a caller-defined install or update command without invoking a shell.
    pub fn run_custom(&self, tool: &CustomTool, action: CustomAction) -> Result<()> {
        let args = match action {
            CustomAction::Install => &tool.install_args,
            CustomAction::Update => &tool.update_args,
        };

        run_checked(&tool.executable, args, None)
    }

    fn run_zvm_install(&self, with_zls: bool) -> Result<()> {
        validate_version(&self.config.zig_version)?;
        let zvm = self.require_zvm()?;

        let mut args = vec![OsString::from("install"), OsString::from("--force")];
        if with_zls {
            args.push(OsString::from("--zls"));
        }
        args.push(OsString::from(&self.config.zig_version));

        run_checked(&zvm, &args, None)
    }

    fn require_zvm(&self) -> Result<PathBuf> {
        locate_tool(Tool::Zvm, &self.config).ok_or_else(|| UpdateError::MissingExecutable {
            name: String::from("zvm"),
            hint: String::from(
                "install ZVM first with 'zig-update install zvm', then open a new terminal",
            ),
        })
    }
}

fn current_home() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        env::var_os("USERPROFILE")
            .or_else(|| env::var_os("HOME"))
            .map(PathBuf::from)
    }
    #[cfg(not(windows))]
    {
        env::var_os("HOME")
            .or_else(|| env::var_os("USERPROFILE"))
            .map(PathBuf::from)
    }
}

fn validate_version(version: &str) -> Result<()> {
    let valid = !version.is_empty()
        && version.len() <= 100
        && !version.starts_with('-')
        && version
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_' | b'+'));

    if valid {
        Ok(())
    } else {
        Err(UpdateError::InvalidVersion(version.to_owned()))
    }
}

fn run_checked(program: &Path, args: &[OsString], cwd: Option<&Path>) -> Result<()> {
    let mut command = Command::new(program);
    command.args(args);
    if let Some(directory) = cwd {
        command.current_dir(directory);
    }

    let status = command
        .status()
        .map_err(|source| UpdateError::CommandStart {
            program: program.to_path_buf(),
            source,
        })?;

    if status.success() {
        Ok(())
    } else {
        Err(UpdateError::CommandFailed {
            program: program.to_path_buf(),
            status: status.code(),
        })
    }
}

fn probe_version(program: &Path) -> Option<String> {
    let output: Output = Command::new(program).arg("--version").output().ok()?;
    let text = if output.stdout.is_empty() {
        String::from_utf8_lossy(&output.stderr)
    } else {
        String::from_utf8_lossy(&output.stdout)
    };
    let line = text.lines().next()?.trim();

    if line.is_empty() {
        None
    } else {
        Some(line.to_owned())
    }
}

fn locate_tool(tool: Tool, config: &Config) -> Option<PathBuf> {
    let name = tool.executable_name();
    let mut candidates = Vec::new();

    match tool {
        Tool::Zvm => {
            candidates.push(config.zvm_install.join(executable_filename("zvm")));
            candidates.push(
                config
                    .zvm_root
                    .join("self")
                    .join(executable_filename("zvm")),
            );
            candidates.push(config.zvm_root.join("bin").join(executable_filename("zvm")));
        }
        Tool::Zig | Tool::Zls => {
            candidates.push(config.zvm_root.join("bin").join(executable_filename(name)));
        }
        Tool::Git | Tool::Curl | Tool::Bash | Tool::PowerShell => {}
    }

    candidates
        .into_iter()
        .find(|path| path.is_file())
        .or_else(|| {
            find_program(tool.executable_name()).or_else(|| match tool {
                Tool::Curl => find_program("curl"),
                Tool::PowerShell => find_program("powershell").or_else(|| find_program("pwsh")),
                _ => find_program(name),
            })
        })
}

fn executable_filename(name: &str) -> OsString {
    if cfg!(windows) {
        OsString::from(format!("{name}.exe"))
    } else {
        OsString::from(name)
    }
}

fn find_program(name: &str) -> Option<PathBuf> {
    let path_value = env::var_os("PATH")?;
    let names = executable_names(name);

    for directory in env::split_paths(&path_value) {
        for candidate_name in &names {
            let candidate = directory.join(candidate_name);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }

    None
}

fn executable_names(name: &str) -> Vec<OsString> {
    if !cfg!(windows) {
        return vec![OsString::from(name)];
    }

    if Path::new(name).extension().is_some() {
        return vec![OsString::from(name)];
    }

    let extensions = env::var_os("PATHEXT")
        .map(|value| value.to_string_lossy().into_owned())
        .unwrap_or_else(|| String::from(".COM;.EXE;.BAT;.CMD"));

    let mut names = vec![OsString::from(name)];
    for extension in extensions.split(';').filter(|value| !value.is_empty()) {
        names.push(OsString::from(format!("{name}{extension}")));
    }
    names
}

fn create_temp_file_path(extension: &str) -> Result<PathBuf> {
    let directory = env::temp_dir();
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();

    for _ in 0..100 {
        let sequence = TEMP_SEQUENCE.fetch_add(1, Ordering::Relaxed);
        let name = format!(
            "zig-update-{}-{now}-{sequence}.{extension}",
            std::process::id()
        );
        let path = directory.join(name);

        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }

        match options.open(&path) {
            Ok(_) => return Ok(path),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(source) => {
                return Err(UpdateError::Io {
                    operation: "create temporary installer file",
                    path,
                    source,
                });
            }
        }
    }

    Err(UpdateError::Io {
        operation: "create a unique temporary installer file",
        path: directory,
        source: io::Error::new(io::ErrorKind::AlreadyExists, "temporary name collisions"),
    })
}

fn download_https(url: &str, destination: &Path) -> Result<()> {
    let curl = find_program(if cfg!(windows) { "curl.exe" } else { "curl" })
        .or_else(|| find_program("curl"))
        .ok_or_else(|| UpdateError::MissingExecutable {
            name: String::from("curl"),
            hint: String::from("install curl and retry; the program does not fall back to an unsafe shell pipeline"),
        })?;

    let args = vec![
        OsString::from("--fail"),
        OsString::from("--location"),
        OsString::from("--silent"),
        OsString::from("--show-error"),
        OsString::from("--proto"),
        OsString::from("=https"),
        OsString::from("--proto-redir"),
        OsString::from("=https"),
        OsString::from("--tlsv1.2"),
        OsString::from("--connect-timeout"),
        OsString::from("15"),
        OsString::from("--max-time"),
        OsString::from("120"),
        OsString::from("--output"),
        destination.as_os_str().to_owned(),
        OsString::from(url),
    ];

    run_checked(&curl, &args, None)
}

/// Detect whether a program exists in PATH.
pub fn executable_available(name: &str) -> bool {
    find_program(name).is_some()
}

/// Return the path to the currently detected executable for a built-in tool.
pub fn executable_path(tool: Tool) -> Option<PathBuf> {
    let config = Config::new().ok()?;
    locate_tool(tool, &config)
}

/// Join an argument list for display only. This is not used to execute commands.
pub fn display_args(args: &[OsString]) -> String {
    args.iter()
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_normal_zig_versions() {
        assert!(validate_version("master").is_ok());
        assert!(validate_version("stable").is_ok());
        assert!(validate_version("0.15.2").is_ok());
        assert!(validate_version("0.18.0-dev.1452+1261d08ff").is_ok());
    }

    #[test]
    fn rejects_option_and_path_like_versions() {
        assert!(validate_version("--help").is_err());
        assert!(validate_version("../master").is_err());
        assert!(validate_version("").is_err());
    }

    #[test]
    fn validates_custom_tool_names() {
        assert!(CustomTool::new("ripgrep", "cargo", vec![], vec![]).is_ok());
        assert!(CustomTool::new("bad name", "cargo", vec![], vec![]).is_err());
    }
}
