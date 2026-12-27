<p align="center">
  <img src="assets/cover.svg" width="100%" alt="Tê Tê: cảnh hồ đêm trăng vẽ bằng pixel. Con tê tê đi dọc bờ hồ, cuộn tròn lại rồi lăn đi.">
</p>

<h3 align="center">Người chăm máy điềm đạm, ngay trong terminal</h3>

<p align="center">
  Xem máy khỏe tới đâu, dọn đúng những thứ chắc chắn là rác,<br>
  và lấy lại được nếu bạn đổi ý.
</p>

<p align="center">
  <img alt="Trạng thái: bản sớm" src="https://img.shields.io/badge/trạng_thái-bản_sớm-e8b765?style=for-the-badge&labelColor=10212b">
  <img alt="Viết bằng Rust" src="https://img.shields.io/badge/viết_bằng-Rust-b06f38?style=for-the-badge&labelColor=10212b&logo=rust&logoColor=ece8d4">
  <img alt="Windows trước" src="https://img.shields.io/badge/Windows-trước-5b9bab?style=for-the-badge&labelColor=10212b">
  <a href="LICENSE"><img alt="Giấy phép: GPL-3.0" src="https://img.shields.io/badge/giấy_phép-GPL--3.0-86c79a?style=for-the-badge&labelColor=10212b"></a>
</p>

<p align="center"><a href="README.md">English</a> · <b>Tiếng Việt</b></p>

<br>

<p align="center">
  <img src="assets/demo-vi.webp" width="100%" alt="Demo: Tê Tê xem máy, chuyển 10,4 GB rác vào Thùng rác, xóa hẳn, rồi trăng tròn dần.">
</p>

<p align="center"><sub>Trăng là điểm sức khỏe của máy. Dọn rác xong, trăng tròn dần, và con tê tê ra bờ hồ đi dạo.</sub></p>

> [!NOTE]
> Đây là bản beta. Tải bản Windows ở [Releases](https://github.com/bavanchun/tete/releases): giải nén rồi chạy `tete.exe` trong Windows Terminal. Hình ở đây lấy từ bản mẫu bấm được, với số liệu ví dụ.

## Chạy thử

Muốn tự build thì cần cài [Rust](https://rustup.rs); dự án tự chọn đúng phiên bản.

```powershell
git clone https://github.com/bavanchun/tete
cd tete
cargo run --release -p tete -- --demo
```

`--demo` dùng số liệu bịa và không đụng gì tới máy bạn. Bỏ cờ này đi thì Tê Tê xem máy thật: đọc ổ đĩa, và có thể chuyển file vào Thùng rác, xóa hẳn khỏi đó, bật tắt ứng dụng mở cùng máy, lúc nào cũng phải do bạn bảo. Bản này chưa được dùng nhiều trên máy thật, nên hãy đọc kỹ danh sách trước khi đồng ý.

## Bốn màn hình, không lạc đường

<table>
  <tr>
    <td width="50%" valign="top">
      <img src="assets/health-vi.png" alt="Màn Sức khỏe: 68 điểm, trăng khuyết và vài việc nên xem">
      <p><b>Sức khỏe.</b> Một con điểm và vài việc đáng để tâm. Dãy núi gần là CPU, mặt hồ là RAM.</p>
    </td>
    <td width="50%" valign="top">
      <img src="assets/cleanup-vi.png" alt="Màn Dọn dẹp: các mục xếp theo mức chắc chắn là rác">
      <p><b>Dọn dẹp.</b> Xếp nhóm theo mức chắc chắn. Mỗi dòng nói rõ nó là gì, vì sao dọn được, dọn rồi thì sao.</p>
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <img src="assets/startup-vi.png" alt="Màn Mở cùng máy: danh sách ứng dụng tự chạy khi bật máy">
      <p><b>Mở cùng máy.</b> Chọn ứng dụng nào được mở khi bật máy. Ghim cái bạn cần thì không tắt nhầm được.</p>
    </td>
    <td width="50%" valign="top">
      <img src="assets/drawings-vi.png" alt="Màn Bản vẽ: danh sách file Revit, AutoCAD và ảnh xem trước mặt bằng">
      <p><b>Bản vẽ.</b> Tìm file Revit và AutoCAD, xem trước, biết file lưu bằng phiên bản nào trước khi mở.</p>
    </td>
  </tr>
</table>

## Cẩn thận từ trong thiết kế

Con tê tê không chắc thì cuộn tròn lại. Tê Tê cũng vậy: không biết chắc thì để yên file đó.

- **Có bằng chứng mới làm.** Chỉ thứ qua đủ mọi bước kiểm tra mới được đánh dấu sẵn. Còn lại chờ bạn quyết.
- **Vào Thùng rác trước.** Xóa hẳn là một bước riêng, hỏi lại lần nữa, và lựa chọn an toàn luôn đứng sẵn.
- **Có nhật ký, có hoàn tác.** Mọi thay đổi đều được ghi lại, việc nào lấy lại được thì nói rõ.
- **Nói đúng con số.** Chuyển vào Thùng rác chưa làm ổ đĩa rộng thêm, nên Tê Tê không nói là đã rộng.
- **Thoát là thoát.** Không để lại gì chạy nền.

## Hợp với terminal

- Phong cảnh chấm từng điểm một, bạn dừng tay thì cảnh cũng dừng. Bấm <kbd>M</kbd> để cảnh đứng yên.
- Có tiếng Việt và tiếng Anh, đổi bằng phím <kbd>L</kbd>. Phím tắt được thiết kế để vẫn dùng được khi đang bật bộ gõ.
- Dùng bàn phím hay chuột đều được, cửa sổ nhỏ 80 × 24 vẫn đủ chỗ.

## Các chặng

- [x] Màn Sức khỏe
- [x] Màn Dọn dẹp, có Thùng rác, hoàn tác và nhật ký
- [x] Màn Mở cùng máy
- [x] Màn Bản vẽ
- [ ] Thử thêm trên máy Windows thật
- [x] Bản beta tải về được
- [ ] Bản ổn định
- [ ] macOS và Linux

## Đóng góp

Quy tắc làm việc có trong [CONTRIBUTING.md](CONTRIBUTING.md).

## Ghi công và giấy phép

Cách dọn dẹp của Tê Tê lấy cảm hứng từ [Mole](https://github.com/tw93/Mole) của tw93 và những người đóng góp. Tê Tê là dự án riêng, không thuộc Mole.

Phát hành theo giấy phép [GPL-3.0](LICENSE).
