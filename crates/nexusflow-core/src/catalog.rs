use crate::{format_f64_literal, Block};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BlockCategory {
    BashBuiltins,
    BashBasics,
    Filesystem,
    ProcessAndInit,
    DevOpsAndVms,
    Networking,
    GitAndGitHub,
    TextAndJson,
    MediaAndFfmpeg,
    MathAndVariables,
    AdvancedAndMan,
}

impl BlockCategory {
    pub const ALL: [Self; 11] = [
        Self::BashBuiltins,
        Self::BashBasics,
        Self::Filesystem,
        Self::ProcessAndInit,
        Self::DevOpsAndVms,
        Self::Networking,
        Self::GitAndGitHub,
        Self::TextAndJson,
        Self::MediaAndFfmpeg,
        Self::MathAndVariables,
        Self::AdvancedAndMan,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::BashBuiltins => "Bash Builtins",
            Self::BashBasics => "Bash Basics",
            Self::Filesystem => "Filesystem",
            Self::ProcessAndInit => "Process & Init",
            Self::DevOpsAndVms => "DevOps & VMs",
            Self::Networking => "Networking",
            Self::GitAndGitHub => "Git & GitHub",
            Self::TextAndJson => "Text & JSON",
            Self::MediaAndFfmpeg => "Media & FFmpeg",
            Self::MathAndVariables => "Math & Variables",
            Self::AdvancedAndMan => "Advanced & Man",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PresetKind {
    Command,
    Bash,
    Delay,
    Repeat,
    Rust,
    C,
    Python,
    Note,
}

#[derive(Debug, Clone)]
pub struct BlockPreset {
    pub id: &'static str,
    pub name: &'static str,
    pub category: BlockCategory,
    pub kind: PresetKind,
    pub default_payload: &'static str,
}

impl BlockPreset {
    pub fn into_block(self, instance_id: impl Into<String>) -> Result<Block, String> {
        let id = instance_id.into();
        match self.kind {
            PresetKind::Command => Ok(Block::CommandBlock {
                id,
                command: self.default_payload.to_string(),
            }),
            PresetKind::Bash => Ok(Block::BashBlock {
                id,
                script: self.default_payload.to_string(),
            }),
            PresetKind::Delay => {
                let (seconds, _) = format_f64_literal(self.default_payload)?;
                Ok(Block::Delay { id, seconds })
            }
            PresetKind::Repeat => {
                let times = self
                    .default_payload
                    .trim()
                    .parse::<u32>()
                    .map_err(|error| format!("Invalid Repeat preset count: {error}"))?;
                if times > 1_000_000 {
                    return Err("Repeat preset count cannot exceed one million.".into());
                }
                Ok(Block::Repeat {
                    id,
                    times,
                    body: Vec::new(),
                })
            }
            PresetKind::Rust => Ok(Block::RustBlock {
                id,
                code: self.default_payload.to_string(),
            }),
            PresetKind::C => Ok(Block::CBlock {
                id,
                code: self.default_payload.to_string(),
            }),
            PresetKind::Python => Ok(Block::PythonBlock {
                id,
                code: self.default_payload.to_string(),
            }),
            PresetKind::Note => Ok(Block::NoteBlock {
                id,
                text: self.default_payload.to_string(),
            }),
        }
    }
}

pub fn all_block_presets() -> Vec<BlockPreset> {
    macro_rules! preset {
        ($id:literal, $name:literal, $category:ident, $kind:ident, $payload:literal) => {
            BlockPreset {
                id: $id,
                name: $name,
                category: BlockCategory::$category,
                kind: PresetKind::$kind,
                default_payload: $payload,
            }
        };
    }

    vec![
        // Bash builtins
        preset!("b_bang", "builtin: ! pipeline", BashBuiltins, Bash, "if ! false; then echo \"negated pipeline\"; fi"),
        preset!("b_job_bg", "builtin: job_spec &", BashBuiltins, Bash, "sleep 0.05 &\nwait $!"),
        preset!("b_arith", "builtin: (( expression ))", BashBuiltins, Bash, "x=4; (( x += 3 )); echo \"x=$x\""),
        preset!("b_dot", "builtin: . filename", BashBuiltins, Bash, ". /dev/null; echo \"sourced empty file\""),
        preset!("b_colon", "builtin: :", BashBuiltins, Command, ": \"no-op\""),
        preset!("b_bracket", "builtin: [ ]", BashBuiltins, Command, "[ -d /tmp ] && echo \"/tmp exists\""),
        preset!("b_dbl_bracket", "builtin: [[ expression ]]", BashBuiltins, Bash, "value=artix\n[[ \"$value\" == art* ]] && echo matched"),
        preset!("b_alias", "builtin: alias", BashBuiltins, Command, "alias demo='echo alias'; alias demo"),
        preset!("b_bg", "builtin: bg", BashBuiltins, Bash, "jobs; bg 2>/dev/null || echo \"no stopped job\""),
        preset!("b_bind", "builtin: bind", BashBuiltins, Command, "bind -v 2>/dev/null | head -n 5 || echo \"interactive readline unavailable\""),
        preset!("b_break", "builtin: break", BashBuiltins, Bash, "for i in 1 2 3; do [[ $i == 2 ]] && break; echo \"$i\"; done"),
        preset!("b_builtin", "builtin: builtin", BashBuiltins, Command, "builtin echo \"builtin invoked\""),
        preset!("b_caller", "builtin: caller", BashBuiltins, Bash, "show_caller() { caller 0 || echo \"top-level call\"; }\nshow_caller"),
        preset!("b_case", "builtin: case / esac", BashBuiltins, Bash, "os=linux\ncase \"$os\" in linux) echo Linux;; *) echo Other;; esac"),
        preset!("b_cd", "builtin: cd", BashBuiltins, Command, "cd /tmp && pwd"),
        preset!("b_command", "builtin: command", BashBuiltins, Command, "command -v bash"),
        preset!("b_compgen", "builtin: compgen", BashBuiltins, Command, "compgen -c | head -n 10"),
        preset!("b_complete", "builtin: complete", BashBuiltins, Command, "complete -p 2>/dev/null | head -n 5 || echo \"no completion definitions\""),
        preset!("b_compopt", "builtin: compopt", BashBuiltins, Command, "echo \"compopt configures programmable completion\""),
        preset!("b_continue", "builtin: continue", BashBuiltins, Bash, "for i in 1 2 3; do [[ $i == 2 ]] && continue; echo \"$i\"; done"),
        preset!("b_coproc", "builtin: coproc", BashBuiltins, Bash, "coproc { cat; }\necho hello >&\"${COPROC[1]}\"\nread -r answer <&\"${COPROC[0]}\"\nwait \"$COPROC_PID\"\necho \"$answer\""),
        preset!("b_declare", "builtin: declare", BashBuiltins, Bash, "declare -i count=10\ndeclare -a items=(one two)\necho \"$count ${items[*]}\""),
        preset!("b_dirs", "builtin: dirs", BashBuiltins, Command, "dirs -v"),
        preset!("b_disown", "builtin: disown", BashBuiltins, Bash, "echo \"disown operates on background jobs; none created by this preset\""),
        preset!("b_echo", "builtin: echo", BashBuiltins, Command, "echo -e \"line1\\nline2\""),
        preset!("b_enable", "builtin: enable", BashBuiltins, Command, "enable -a | head -n 12"),
        preset!("b_eval", "builtin: eval", BashBuiltins, Bash, "command_text='echo evaluated safely'\neval \"$command_text\""),
        preset!("b_exec", "builtin: exec", BashBuiltins, Bash, "(exec echo \"replaced subshell\")"),
        preset!("b_exit", "builtin: exit", BashBuiltins, Bash, "echo \"exit only this child shell\"\nexit 0"),
        preset!("b_export", "builtin: export", BashBuiltins, Bash, "export NEXUSFLOW_DEMO=ready\necho \"$NEXUSFLOW_DEMO\""),
        preset!("b_false", "builtin: false", BashBuiltins, Command, "false || echo \"false returned nonzero\""),
        preset!("b_fc", "builtin: fc", BashBuiltins, Command, "echo \"fc edits interactive history; unavailable in this non-interactive block\""),
        preset!("b_fg", "builtin: fg", BashBuiltins, Bash, "jobs; echo \"fg requires a stopped job\""),
        preset!("b_for_list", "builtin: for NAME in WORDS", BashBuiltins, Bash, "for item in alpha beta gamma; do echo \"item=$item\"; done"),
        preset!("b_for_arith", "builtin: for (( ))", BashBuiltins, Bash, "for (( i=0; i<3; i++ )); do echo \"i=$i\"; done"),
        preset!("b_function", "builtin: function / ()", BashBuiltins, Bash, "greet() { echo \"hello $1\"; }\ngreet world"),
        preset!("b_getopts", "builtin: getopts", BashBuiltins, Bash, "set -- -v\nwhile getopts \"v\" opt; do [[ $opt == v ]] && echo verbose; done"),
        preset!("b_hash", "builtin: hash", BashBuiltins, Command, "hash -r; hash"),
        preset!("b_help", "builtin: help", BashBuiltins, Command, "help test"),
        preset!("b_history", "builtin: history", BashBuiltins, Command, "echo \"history is interactive-shell state\""),
        preset!("b_if", "builtin: if / elif / else", BashBuiltins, Bash, "if [[ -n \"$HOME\" ]]; then echo \"HOME is set\"; else echo \"HOME is unset\"; fi"),
        preset!("b_jobs", "builtin: jobs", BashBuiltins, Command, "jobs -l"),
        preset!("b_kill", "builtin: kill", BashBuiltins, Command, "kill -l | head -n 5"),
        preset!("b_let", "builtin: let", BashBuiltins, Bash, "let result=2+3*4; echo \"$result\""),
        preset!("b_local", "builtin: local", BashBuiltins, Bash, "show_local() { local message=inside; echo \"$message\"; }\nshow_local"),
        preset!("b_logout", "builtin: logout", BashBuiltins, Command, "echo \"logout is for interactive login shells\""),
        preset!("b_mapfile", "builtin: mapfile / readarray", BashBuiltins, Bash, "mapfile -t lines < <(printf 'a\\nb\\nc\\n')\nprintf '%s\\n' \"${lines[@]}\""),
        preset!("b_readarray", "builtin: readarray", BashBuiltins, Bash, "readarray -t lines < <(printf 'first\\nsecond\\n')\nprintf '%s\\n' \"${lines[@]}\""),
        preset!("b_popd", "builtin: popd", BashBuiltins, Bash, "pushd /tmp >/dev/null\npopd >/dev/null\npwd"),
        preset!("b_printf", "builtin: printf", BashBuiltins, Command, "printf '%.2f\\n' 3.14159"),
        preset!("b_pushd", "builtin: pushd", BashBuiltins, Bash, "pushd /tmp >/dev/null\npwd\npopd >/dev/null"),
        preset!("b_pwd", "builtin: pwd", BashBuiltins, Command, "pwd -P"),
        preset!("b_read", "builtin: read", BashBuiltins, Bash, "IFS=: read -r first second <<< 'user:value'\necho \"$first $second\""),
        preset!("b_readonly", "builtin: readonly", BashBuiltins, Bash, "readonly immutable=locked\necho \"$immutable\""),
        preset!("b_return", "builtin: return", BashBuiltins, Bash, "check() { return 0; }\ncheck && echo \"returned successfully\""),
        preset!("b_select", "builtin: select", BashBuiltins, Bash, "echo \"select reads from an interactive terminal; use a loop for non-interactive choices\""),
        preset!("b_set", "builtin: set", BashBuiltins, Bash, "set -euo pipefail\necho \"strict shell flags enabled\""),
        preset!("b_shift", "builtin: shift", BashBuiltins, Bash, "set -- first second third\nshift\necho \"$1 $2\""),
        preset!("b_shopt", "builtin: shopt", BashBuiltins, Command, "shopt -p globstar 2>/dev/null || true"),
        preset!("b_source", "builtin: source", BashBuiltins, Bash, "source /dev/null\necho \"sourced empty file\""),
        preset!("b_suspend", "builtin: suspend", BashBuiltins, Command, "echo \"suspend requires an interactive shell\""),
        preset!("b_test", "builtin: test", BashBuiltins, Command, "test -r /etc/hosts && echo \"/etc/hosts is readable\""),
        preset!("b_time", "builtin: time", BashBuiltins, Bash, "time sleep 0.05"),
        preset!("b_times", "builtin: times", BashBuiltins, Command, "times"),
        preset!("b_trap", "builtin: trap", BashBuiltins, Bash, "trap 'echo \"cleanup trap ran\"' EXIT\necho working"),
        preset!("b_true", "builtin: true", BashBuiltins, Command, "true && echo \"true returned zero\""),
        preset!("b_type", "builtin: type", BashBuiltins, Command, "type -a echo cd"),
        preset!("b_typeset", "builtin: typeset", BashBuiltins, Bash, "typeset -i number=7\necho \"$number\""),
        preset!("b_ulimit", "builtin: ulimit", BashBuiltins, Command, "ulimit -n"),
        preset!("b_umask", "builtin: umask", BashBuiltins, Command, "umask -S"),
        preset!("b_unalias", "builtin: unalias", BashBuiltins, Bash, "alias demo='echo hi'\nunalias demo\necho \"alias removed\""),
        preset!("b_unset", "builtin: unset", BashBuiltins, Bash, "value=123\nunset value\necho \"${value:-unset}\""),
        preset!("b_until", "builtin: until", BashBuiltins, Bash, "n=0\nuntil (( n >= 3 )); do echo \"$n\"; ((n += 1)); done"),
        preset!("b_variables", "builtin: variables", BashBuiltins, Command, "printf 'Bash %s, PID %s\\n' \"$BASH_VERSION\" \"$$\""),
        preset!("b_wait", "builtin: wait", BashBuiltins, Bash, "sleep 0.05 &\npid=$!\nwait \"$pid\"\necho \"waited for $pid\""),
        preset!("b_while", "builtin: while", BashBuiltins, Bash, "i=1\nwhile (( i <= 3 )); do echo \"$i\"; ((i += 1)); done"),
        preset!("b_group", "builtin: { COMMANDS; }", BashBuiltins, Command, "{ echo group-one; echo group-two; }"),

        // Bash patterns
        preset!("bb_delay", "Delay (seconds)", BashBasics, Delay, "1.0"),
        preset!("bb_repeat", "Repeat (N times)", BashBasics, Repeat, "3"),
        preset!("bb_note", "Workflow note", BashBasics, Note, "Describe this workflow step"),
        preset!("bb_subshell", "Run in a subshell", BashBasics, Command, "(cd /tmp && pwd)"),
        preset!("bb_pipe", "Pipeline filter", BashBasics, Command, "printf 'b\\na\\nc\\n' | sort"),
        preset!("bb_redirect", "Redirect output", BashBasics, Command, "printf 'preview\\n' | sed 's/preview/redirected/'"),
        preset!("bb_env", "Set a local shell variable", BashBasics, Bash, "label=nexusflow\necho \"$label\""),
        preset!("bb_cond", "Conditional command", BashBasics, Bash, "if test -d /tmp; then echo present; fi"),
        preset!("bb_glob", "Expand a safe glob", BashBasics, Command, "printf '%s\\n' /tmp/* | head -n 10"),
        preset!("bb_pipeline_status", "Pipeline exit status", BashBasics, Bash, "printf 'ok\\n' | grep -q ok\necho \"pipeline status=$?\""),

        // Filesystem
        preset!("fs_df", "Disk space (df -h)", Filesystem, Command, "df -h /"),
        preset!("fs_du", "Directory size (du)", Filesystem, Command, "du -sh . 2>/dev/null || true"),
        preset!("fs_ls", "List files", Filesystem, Command, "ls -la"),
        preset!("fs_find", "Find project files", Filesystem, Command, "find . -maxdepth 2 -type f | head -n 40"),
        preset!("fs_stat", "File metadata (stat)", Filesystem, Command, "stat Cargo.toml"),
        preset!("fs_mkdir", "Create a temporary directory", Filesystem, Command, "mkdir -p /tmp/nexusflow-demo && ls -ld /tmp/nexusflow-demo"),
        preset!("fs_realpath", "Resolve a path", Filesystem, Command, "realpath ."),
        preset!("fs_file", "Identify file type", Filesystem, Command, "file Cargo.toml"),
        preset!("fs_tar_list", "List archive contents", Filesystem, Command, "tar -tf /tmp/example.tar 2>/dev/null || echo \"set an archive path first\""),
        preset!("fs_btrfs", "Btrfs filesystem usage", Filesystem, Command, "btrfs filesystem usage / 2>/dev/null || df -h /"),
        preset!("fs_mounts", "Show mounted filesystems", Filesystem, Command, "findmnt -rn -o TARGET,FSTYPE | head -n 25"),
        preset!("fs_permissions", "Inspect permissions", Filesystem, Command, "stat -c '%A %a %n' ."),

        // Process / init / services
        preset!("pr_ps", "List processes", ProcessAndInit, Command, "ps -ef --forest | head -n 25"),
        preset!("pr_pgrep", "Find matching processes", ProcessAndInit, Command, "pgrep -a bash || true"),
        preset!("pr_timeout", "Run a bounded command", ProcessAndInit, Command, "timeout 2s sh -c 'echo completed'"),
        preset!("pr_nice", "Inspect nice levels", ProcessAndInit, Command, "ps -o pid,ni,comm -p $$"),
        preset!("pr_init", "Detect init system", ProcessAndInit, Command, "ps -p 1 -o comm="),
        preset!("pr_sv", "Check service manager tools", ProcessAndInit, Command, "command -v sv dinitctl systemctl || true"),
        preset!("pr_dmesg", "Recent kernel warnings", ProcessAndInit, Command, "dmesg --level=err,warn 2>/dev/null | tail -n 20 || true"),
        preset!("pr_open_files", "Open file summary", ProcessAndInit, Command, "ls -l /proc/$$/fd"),
        preset!("pr_uptime", "System uptime", ProcessAndInit, Command, "uptime"),
        preset!("pr_signal_list", "List signal names", ProcessAndInit, Command, "kill -l | head -n 10"),
        preset!("pr_service_status", "Show running services (runit)", ProcessAndInit, Command, "sv status /var/service/* 2>/dev/null || echo \"runit service directory unavailable\""),
        preset!("pr_journal", "Recent system log lines", ProcessAndInit, Command, "journalctl -n 10 --no-pager 2>/dev/null || echo \"journalctl unavailable\""),

        // DevOps / VMs
        preset!("do_cargo_test", "Cargo workspace tests", DevOpsAndVms, Command, "cargo test --workspace"),
        preset!("do_cargo_check", "Cargo workspace check", DevOpsAndVms, Command, "cargo check --workspace"),
        preset!("do_cargo_release", "Cargo release build", DevOpsAndVms, Command, "cargo build --release"),
        preset!("do_podman_ps", "List Podman containers", DevOpsAndVms, Command, "podman ps -a 2>/dev/null || docker ps -a 2>/dev/null || echo \"container runtime unavailable\""),
        preset!("do_qemu", "Check QEMU availability", DevOpsAndVms, Command, "command -v qemu-system-x86_64 || echo \"QEMU not installed\""),
        preset!("do_kvm", "Check KVM device", DevOpsAndVms, Command, "ls -l /dev/kvm 2>/dev/null || echo \"KVM device unavailable\""),
        preset!("do_smart", "Inspect NVMe health", DevOpsAndVms, Command, "command -v smartctl && smartctl -a /dev/nvme0n1 2>/dev/null | head -n 20 || echo \"smartctl/device unavailable\""),
        preset!("do_pacman_cache", "Inspect package cache size", DevOpsAndVms, Command, "du -sh /var/cache/pacman/pkg ~/.cache 2>/dev/null || true"),
        preset!("do_container_info", "Container runtime versions", DevOpsAndVms, Command, "podman --version 2>/dev/null || docker --version 2>/dev/null || echo unavailable"),
        preset!("do_virtualization", "Check virtualization support", DevOpsAndVms, Command, "grep -m1 -E 'vmx|svm' /proc/cpuinfo || echo \"no virtualization flag found\""),

        // Networking
        preset!("net_ip", "IP addresses and routes", Networking, Command, "ip -br addr; ip route"),
        preset!("net_sockets", "Listening sockets", Networking, Command, "ss -tulpn 2>/dev/null || ss -tuln"),
        preset!("net_ping", "Ping a public resolver", Networking, Command, "ping -c 2 1.1.1.1"),
        preset!("net_curl", "Fetch example HTTP headers", Networking, Command, "curl -sSI --max-time 5 https://example.com | head -n 10"),
        preset!("net_dns", "Resolve a hostname", Networking, Command, "getent ahosts example.com | head -n 5"),
        preset!("net_route", "Show route to destination", Networking, Command, "ip route get 1.1.1.1"),
        preset!("net_interfaces", "Network interface details", Networking, Command, "ip -details link show | head -n 35"),
        preset!("net_curl_json", "Fetch JSON over HTTPS", Networking, Command, "curl -fsS --max-time 5 https://httpbin.org/json | head -c 500"),
        preset!("net_proxy", "Show proxy variable names only", Networking, Bash, "for name in HTTP_PROXY HTTPS_PROXY ALL_PROXY; do if [[ -v $name ]]; then echo \"$name is set\"; else echo \"$name is unset\"; fi; done"),

        // Git / GitHub
        preset!("git_status", "Git working-tree status", GitAndGitHub, Command, "git status --short"),
        preset!("git_diff", "Git diff summary", GitAndGitHub, Command, "git diff --stat"),
        preset!("git_log", "Recent Git history", GitAndGitHub, Command, "git log -n 10 --oneline --graph"),
        preset!("git_branch", "List local branches", GitAndGitHub, Command, "git branch --list"),
        preset!("git_diff_check", "Check whitespace errors", GitAndGitHub, Command, "git diff --check"),
        preset!("git_push_dry", "Preview Git push", GitAndGitHub, Command, "git push --dry-run"),
        preset!("gh_version", "GitHub CLI version", GitAndGitHub, Command, "gh --version"),
        preset!("gh_repo", "Show current GitHub repository", GitAndGitHub, Command, "gh repo view"),
        preset!("gh_pr_list", "List GitHub pull requests", GitAndGitHub, Command, "gh pr list --limit 10"),
        preset!("gh_release_list", "List GitHub releases", GitAndGitHub, Command, "gh release list --limit 10"),

        // Text / JSON
        preset!("tj_grep", "Search source text", TextAndJson, Command, "grep -rn \"Block\" crates/ src/ | head -n 20"),
        preset!("tj_sed", "Transform stream text", TextAndJson, Command, "printf 'foo\\nbar\\n' | sed 's/foo/baz/'"),
        preset!("tj_awk", "Format columns with awk", TextAndJson, Command, "df -h / | awk 'NR==2 {print $1, $4 \" available\"}'"),
        preset!("tj_jq", "Query JSON with jq", TextAndJson, Command, "printf '{\"name\":\"nexusflow\",\"version\":1}' | jq '.name'"),
        preset!("tj_sort", "Sort and deduplicate lines", TextAndJson, Command, "printf 'b\\na\\na\\nc\\n' | sort | uniq -c"),
        preset!("tj_wc", "Count lines and bytes", TextAndJson, Command, "wc -l Cargo.toml README.md"),
        preset!("tj_cut", "Cut delimited fields", TextAndJson, Command, "printf 'a:b:c\\n' | cut -d: -f2"),
        preset!("tj_tr", "Translate characters", TextAndJson, Command, "printf 'artix\\n' | tr 'a-z' 'A-Z'"),
        preset!("tj_json_validate", "Validate JSON with Python", TextAndJson, Command, "printf '{\"ok\":true}' | python3 -m json.tool"),
        preset!("tj_base64", "Encode text as Base64", TextAndJson, Command, "printf nexusflow | base64"),
        preset!("tj_xargs", "Preview xargs input", TextAndJson, Command, "printf 'one\\ntwo\\n' | xargs -n1 printf 'item=%s\\n'"),

        // Media / FFmpeg
        preset!("mm_ffmpeg_version", "FFmpeg version", MediaAndFfmpeg, Command, "ffmpeg -version | head -n 3"),
        preset!("mm_ffprobe", "Inspect media with ffprobe", MediaAndFfmpeg, Command, "ffprobe -v error -show_format input.mp4"),
        preset!("mm_transcode", "Transcode video with FFmpeg", MediaAndFfmpeg, Command, "ffmpeg -n -i input.mp4 -c:v libx264 -crf 23 -c:a aac output.mp4"),
        preset!("mm_trim", "Trim media clip", MediaAndFfmpeg, Command, "ffmpeg -n -ss 00:00:05 -t 00:00:10 -i input.mp4 -c copy cut.mp4"),
        preset!("mm_audio", "Extract audio stream", MediaAndFfmpeg, Command, "ffmpeg -n -i input.mp4 -vn -c:a copy audio.m4a"),
        preset!("mm_metadata", "Read media metadata", MediaAndFfmpeg, Command, "ffprobe -v error -show_entries format=duration,size -of default=noprint_wrappers=1 input.mp4"),
        preset!("mm_image", "Convert an image", MediaAndFfmpeg, Command, "ffmpeg -i input.png output.webp"),

        // Math / variables
        preset!("mv_bc", "Floating point math with bc", MathAndVariables, Command, "echo 'scale=4; 1024 / 3' | bc"),
        preset!("mv_seq", "Generate a numeric sequence", MathAndVariables, Command, "seq 1 10"),
        preset!("mv_numfmt", "Format a byte count", MathAndVariables, Command, "numfmt --to=iec 536870912"),
        preset!("mv_env_safe", "Show selected environment settings", MathAndVariables, Command, "printf 'SHELL=%s\\nLANG=%s\\n' \"${SHELL:-unset}\" \"${LANG:-unset}\""),
        preset!("mv_parameter", "Parameter expansion default", MathAndVariables, Bash, "config=\"\"\necho \"${config:-fallback}\""),
        preset!("mv_arithmetic", "Bash integer arithmetic", MathAndVariables, Bash, "a=12; b=5; echo \"$((a * b + 2))\""),
        preset!("mv_rust", "Inline Rust snippet", MathAndVariables, Rust, "println!(\"Rust block running\");"),
        preset!("mv_c", "Inline C snippet", MathAndVariables, C, "puts(\"C block running\");"),
        preset!("mv_python", "Inline Python snippet", MathAndVariables, Python, "print(\"Python block running\")"),
        preset!("mv_export", "Export a workflow-local variable", MathAndVariables, Bash, "export NEXUSFLOW_SAMPLE=enabled\necho \"$NEXUSFLOW_SAMPLE\""),

        // Advanced / man / debugging
        preset!("ad_man_bash", "Read the Bash manual", AdvancedAndMan, Command, "MANPAGER=cat man -P cat bash | head -n 40"),
        preset!("ad_apropos", "Search manual page names", AdvancedAndMan, Command, "apropos -s 1,8 process 2>/dev/null | head -n 20 || true"),
        preset!("ad_info", "Browse GNU Info documentation", AdvancedAndMan, Command, "info --subnodes -o - bash 2>/dev/null | head -n 30 || true"),
        preset!("ad_lsof", "Inspect open files", AdvancedAndMan, Command, "lsof -p $$ 2>/dev/null | head -n 20 || true"),
        preset!("ad_strace", "Trace a harmless process", AdvancedAndMan, Command, "strace -c true"),
        preset!("ad_readelf", "Inspect an ELF header", AdvancedAndMan, Command, "readelf -h /bin/sh"),
        preset!("ad_objdump", "Inspect executable symbols", AdvancedAndMan, Command, "objdump -d /bin/true | head -n 25"),
        preset!("ad_shellcheck", "Check ShellCheck availability", AdvancedAndMan, Command, "shellcheck --version || echo \"ShellCheck not installed\""),
        preset!("ad_bash_version", "Show Bash version details", AdvancedAndMan, Command, "bash --version | head -n 2"),
        preset!("ad_sysrq", "Read Magic SysRq setting", AdvancedAndMan, Command, "cat /proc/sys/kernel/sysrq"),
        preset!("ad_env_syntax", "Inspect command resolution", AdvancedAndMan, Command, "type -a bash cargo rustc"),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{transpile_blocks_to_rust, BlockProgram};
    use std::collections::HashSet;

    #[test]
    fn all_presets_have_unique_ids_and_valid_defaults() {
        let presets = all_block_presets();
        assert!(
            presets.len() >= 100,
            "expected at least 100 presets, got {}",
            presets.len()
        );

        let mut seen_ids = HashSet::new();
        let mut program = BlockProgram::default();
        for (index, preset) in presets.into_iter().enumerate() {
            assert!(
                !preset.id.trim().is_empty(),
                "preset at index {index} has empty id"
            );
            assert!(
                !preset.name.trim().is_empty(),
                "preset '{}' has empty name",
                preset.id
            );
            assert!(
                !preset.default_payload.trim().is_empty(),
                "preset '{}' has empty default payload",
                preset.id
            );
            assert!(
                seen_ids.insert(preset.id),
                "duplicate preset id '{}'",
                preset.id
            );

            match preset.kind {
                PresetKind::Delay => {
                    let (seconds, _) = format_f64_literal(preset.default_payload)
                        .unwrap_or_else(|error| panic!("invalid Delay '{}': {error}", preset.id));
                    assert!(seconds >= 0.0);
                }
                PresetKind::Repeat => {
                    let count = preset
                        .default_payload
                        .trim()
                        .parse::<u32>()
                        .unwrap_or_else(|error| panic!("invalid Repeat '{}': {error}", preset.id));
                    assert!(count > 0 && count <= 1_000_000);
                }
                _ => {}
            }
            program
                .blocks
                .push(preset.into_block(format!("preset-{index}")).unwrap());
        }

        let rust = transpile_blocks_to_rust(&program.blocks, 0)
            .expect("all preset blocks should transpile to Rust");
        assert!(!rust.trim().is_empty());
    }
}
