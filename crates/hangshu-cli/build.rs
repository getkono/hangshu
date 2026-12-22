//! Records what `hangshu -V` reports about the build.

use std::{
    env, fs,
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

fn main() {
    println!("cargo:rerun-if-changed=../../.git/HEAD");
    println!("cargo:rerun-if-changed=../../.git/index");
    println!("cargo:rerun-if-env-changed=SOURCE_DATE_EPOCH");
    let rustc = run(&env::var("RUSTC").unwrap_or_else(|_| "rustc".into()), &["-vV"]);
    let release =
        rustc.as_deref().and_then(|text| text.lines().find_map(|l| l.strip_prefix("release: ")));
    let release = release.unwrap_or("unknown");
    let channel = ["nightly", "beta"].into_iter().find(|c| release.contains(c)).unwrap_or("stable");
    let values = [
        ("COMMIT", commit().unwrap_or_else(|| "unknown".into())),
        ("BUILT", rfc3339(epoch())),
        ("PROFILE", env::var("PROFILE").unwrap_or_default()),
        ("RUSTC", format!("rustc {release} · {channel}")),
        ("TARGET", env::var("TARGET").unwrap_or_default()),
    ];
    for (key, value) in values {
        println!("cargo:rustc-env=HANGSHU_{key}={value}");
    }
}

fn run(program: &str, args: &[&str]) -> Option<String> {
    let output = Command::new(program).args(args).output().ok().filter(|o| o.status.success())?;
    Some(String::from_utf8(output.stdout).ok()?.trim().to_owned())
}

/// The commit of this checkout or, in a package from crates.io, the one it was published from.
fn commit() -> Option<String> {
    if let Ok(packaged) = fs::read_to_string(".cargo_vcs_info.json") {
        let hash = packaged.split("\"sha1\": \"").nth(1)?;
        return hash.get(..9).map(Into::into);
    }
    let hash = run("git", &["rev-parse", "--short=9", "HEAD"])?;
    let dirty = run("git", &["status", "--porcelain"]).is_some_and(|changes| !changes.is_empty());
    Some(if dirty { hash + " (dirty)" } else { hash })
}

fn epoch() -> i64 {
    let fixed = env::var("SOURCE_DATE_EPOCH").ok().and_then(|text| text.parse().ok());
    fixed.unwrap_or_else(|| {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
        i64::try_from(now.as_secs()).unwrap_or_default()
    })
}

/// Howard Hinnant's `civil_from_days`.
fn rfc3339(epoch: i64) -> String {
    let (days, seconds) = (epoch.div_euclid(86_400) + 719_468, epoch.rem_euclid(86_400));
    let (era, day_of_era) = (days.div_euclid(146_097), days.rem_euclid(146_097));
    let year = (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year + year / 4 - year / 100);
    let shifted = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted + 2) / 5 + 1;
    let month = if shifted < 10 { shifted + 3 } else { shifted - 9 };
    let year = year + era * 400 + i64::from(month <= 2);
    let (hour, minute, second) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z")
}
