//! Downloads that developer tools keep and fetch again on demand.

use std::path::PathBuf;

use tete_core::{Area, Phrase};

use super::{Cache, items, under};
use crate::context::Scan;

#[derive(Clone, Copy)]
enum Base {
    Home,
    Local,
}

struct Tool {
    id: &'static str,
    name: &'static str,
    base: Base,
    /// The folder the caches are in. Never moved itself.
    root: &'static str,
    caches: &'static [&'static str],
    programs: &'static [&'static str],
}

const TOOLS: [Tool; 5] = [
    Tool {
        id: "npm",
        name: "npm",
        base: Base::Local,
        root: "npm-cache",
        caches: &["_cacache"],
        programs: &["node.exe"],
    },
    Tool {
        id: "pip",
        name: "pip",
        base: Base::Local,
        root: "pip",
        caches: &["cache"],
        programs: &["python.exe", "pythonw.exe", "py.exe", "pip.exe", "pip3.exe"],
    },
    Tool {
        id: "nuget",
        name: "NuGet",
        base: Base::Local,
        root: "NuGet",
        caches: &["v3-cache"],
        programs: &["dotnet.exe", "msbuild.exe", "devenv.exe", "nuget.exe"],
    },
    Tool {
        id: "gradle",
        name: "Gradle",
        base: Base::Home,
        root: ".gradle",
        caches: &["caches"],
        programs: &["java.exe", "javaw.exe", "studio64.exe", "idea64.exe"],
    },
    Tool {
        id: "cargo",
        name: "Cargo",
        base: Base::Home,
        root: ".cargo/registry",
        caches: &["cache", "src"],
        programs: &["cargo.exe", "rustc.exe", "rust-analyzer.exe"],
    },
];

pub fn run(scan: &Scan) {
    for tool in &TOOLS {
        report(scan, tool);
    }
}

fn report(scan: &Scan, tool: &Tool) {
    let base: Option<&PathBuf> = match tool.base {
        Base::Home => scan.folders.home.as_ref(),
        Base::Local => scan.folders.local_data.as_ref(),
    };
    let Some(root) = base.map(|base| under(base, tool.root)) else {
        return;
    };
    let caches = tool.caches.iter().map(|name| root.join(name)).collect();
    let name = tool.name;
    Cache {
        rule: "dev.package.cache",
        id: Some(tool.id),
        area: Area::Temp,
        owner: name,
        programs: tool.programs,
        name: Phrase::with(|lang| lang.pick(format!("Gói tải sẵn của {name}"), format!("{name} downloads"))),
        about: Phrase::with(|lang| {
            lang.pick(
                format!("Thư viện {name} đã tải, giữ lại để lần sau khỏi tải."),
                format!("Libraries {name} downloaded and keeps for next time."),
            )
        }),
        outcome: Phrase::new(
            "Lần dựng dự án kế tiếp phải tải lại, cần có mạng.",
            "The next build downloads them again, so it needs the internet.",
        ),
        safe: Phrase::new("Không phải mã nguồn của bạn", "Not your own source code"),
    }
    .report(scan, &root, items(scan, &root, caches));
}

#[cfg(test)]
mod tests {
    use tete_core::{Area, Group};

    use crate::testing::{MB, Pc};

    const RULE: &str = "dev.package.cache";

    #[test]
    fn the_download_cache_is_taken_and_the_tool_is_not() {
        let pc = Pc::new();
        pc.file("home/.cargo/registry/cache/index/a.crate", 3 * MB, 0);
        pc.file("home/.cargo/bin/tool", 9 * MB, 0);
        let cache = pc.scan(Area::Temp).rule(RULE);
        assert_eq!(cache.group, Group::Cache);
        assert_eq!(cache.bytes, 3 * MB);
        assert!(cache.targets[0].path.ends_with("cache"));
    }

    #[test]
    fn a_running_tool_holds_its_cache() {
        let mut pc = Pc::new();
        pc.file("Local/npm-cache/_cacache/x", 3 * MB, 0);
        pc.run("Programs/node/node.exe");
        let cache = pc.scan(Area::Temp).rule(RULE);
        assert_eq!(cache.group, Group::Hold);
        assert_eq!(cache.reason.vi, "npm đang mở");
        assert!(cache.targets.is_empty());
    }
}
