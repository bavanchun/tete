//! Web pages Steam keeps. The folder around the caches also holds the
//! sign-in, so it is never taken as a whole.

use tete_core::{Area, Phrase};

use super::browsers::chromium_caches;
use super::{Cache, items, under};
use crate::context::Scan;

pub fn run(scan: &Scan) {
    let Some(local) = &scan.folders.local_data else {
        return;
    };
    let home = under(local, "Steam/htmlcache");
    let caches = chromium_caches(scan, &home);
    Cache {
        rule: "win.steam.webcache",
        id: None,
        area: Area::Steam,
        owner: "Steam",
        programs: &["steam.exe", "steamwebhelper.exe"],
        name: Phrase::new("Trang web lưu tạm của Steam", "Saved Steam web pages"),
        about: Phrase::new(
            "Hình ảnh và trang cửa hàng Steam lưu lại để mở nhanh hơn.",
            "Images and store pages Steam keeps so they open faster.",
        ),
        outcome: Phrase::new(
            "Lần đầu mở cửa hàng Steam chậm hơn một chút.",
            "The Steam store opens a little slower the first time.",
        ),
        safe: Phrase::new("Không đụng phần giữ đăng nhập", "Your sign-in is left alone"),
    }
    .report(scan, &home, items(scan, &home, caches));
}

#[cfg(test)]
mod tests {
    use tete_core::{Area, Group};

    use crate::testing::{MB, Pc};

    const RULE: &str = "win.steam.webcache";

    fn steam() -> Pc {
        let pc = Pc::new();
        pc.file("Local/Steam/htmlcache/Default/Cache/Cache_Data/f", 4 * MB, 0);
        pc.file("Local/Steam/htmlcache/GrShaderCache/data_0", MB, 0);
        pc.file("Local/Steam/htmlcache/Default/Network/Cookies", 3 * MB, 0);
        pc.file("Local/Steam/htmlcache/Default/Web Data", 3 * MB, 0);
        pc
    }

    #[test]
    fn the_caches_go_and_the_sign_in_stays() {
        let cache = steam().scan(Area::Steam).rule(RULE);
        assert_eq!(cache.group, Group::Cache);
        assert_eq!(cache.bytes, 5 * MB);
        assert!(!cache.targets.iter().any(|t| t.path.ends_with("htmlcache")));
    }

    #[test]
    fn a_running_helper_is_enough_to_wait() {
        let mut pc = steam();
        pc.run("Programs/Steam/bin/steamwebhelper.exe");
        assert_eq!(pc.scan(Area::Steam).rule(RULE).group, Group::Hold);
    }
}
