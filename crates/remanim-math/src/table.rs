//! Table & MathTable — mobject tabel, padanan
//! `manim.mobject.table.Table` / `MathTable` ManimCE.
//!
//! Sel dirender satu family VMobject per sel — teks biasa via
//! [`TextRenderer`] (`Table`) atau LaTeX-subset via [`MathTex`]
//! (`MathTable`) — lalu disusun grid baris x kolom dengan jarak
//! `h_buff`/`v_buff` antar slot, plus garis grid yang digambar DI
//! BAWAH entri (urutan submobject: garis dulu, entri kemudian).
//!
//! Invariant layout `Table::vm.submobjects`:
//! `[h_lines, v_lines, entry(0,0), entry(0,1), ..., entry(rows-1, cols-1)]`
//! — padanan `get_horizontal_lines()` / `get_vertical_lines()` /
//! `get_entries()` ManimCE.
//!
//! Seperti ManimCE, garis antar baris/kolom selalu ada (tepat di
//! tengah celah antar slot) dan `include_outer_lines` menambahkan
//! garis tepi luar. Garis horizontal membentang melewati kiri/kanan
//! grid sebanyak `h_buff / 2`, garis vertikal melewati atas/bawah
//! sebanyak `v_buff / 2`, sehingga garis tepi nyambung di sudut.
//!
//! Sel LaTeX invalid pada `MathTable` mengembalikan `Err` (tidak
//! di-skip) — padanan kegagalan kompilasi LaTeX di Manim. Sel string
//! kosong valid dan menjadi entri berukuran nol.
//!
//! Contoh:
//! ```
//! use remanim_math::{Table, TextRenderer};
//!
//! let renderer = TextRenderer::builtin_only();
//! let table = Table::with_renderer(
//!     &[&["Nama", "Nilai"], &["Ali", "90"]],
//!     &renderer,
//! )
//! .unwrap();
//! assert_eq!(table.get_entries().len(), 4);
//! let vm = table.into_vmobject();
//! assert!(vm.family_curve_count() > 0);
//! ```

use remanim_core::mobject::{Rgba, VMobject};
use remanim_core::point::Point3D;
use remanim_core::shapes::line;

use crate::error::MathError;
use crate::mathtex::MathTex;
use crate::text::TextRenderer;

/// Jarak horizontal default antar kolom (unit scene).
pub const DEFAULT_H_BUFF: f32 = 0.4;
/// Jarak vertikal default antar baris (unit scene).
pub const DEFAULT_V_BUFF: f32 = 0.4;

/// Alignment sel di dalam slot kolomnya (padanan `alignment=`
/// ManimCE; default Center).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CellAlignment {
    /// Tepi kiri sel rata dengan tepi kiri slot kolom.
    Left,
    /// Sel di-center horizontal di slot kolomnya (default ManimCE).
    #[default]
    Center,
    /// Tepi kanan sel rata dengan tepi kanan slot kolom.
    Right,
}

/// Konfigurasi layout tabel.
#[derive(Debug, Clone)]
pub struct TableConfig {
    /// Jarak horizontal antar kolom.
    pub h_buff: f32,
    /// Jarak vertikal antar baris.
    pub v_buff: f32,
    /// Alignment sel dalam slot kolomnya (default Center).
    pub alignment: CellAlignment,
    /// Warna isi sel.
    pub color: Rgba,
    /// Tambahkan garis tepi luar (padanan `include_outer_lines=`
    /// ManimCE). Garis antar baris/kolom tetap digambar tanpa ini.
    pub include_outer_lines: bool,
    /// Warna garis grid.
    pub line_color: Rgba,
    /// Tebal garis grid.
    pub line_width: f32,
}

impl Default for TableConfig {
    fn default() -> Self {
        Self {
            h_buff: DEFAULT_H_BUFF,
            v_buff: DEFAULT_V_BUFF,
            alignment: CellAlignment::Center,
            color: Rgba::WHITE,
            include_outer_lines: false,
            line_color: Rgba::WHITE,
            line_width: 4.0,
        }
    }
}

impl TableConfig {
    /// Konfigurasi default.
    pub fn new() -> Self {
        Self::default()
    }

    /// Atur jarak horizontal antar kolom.
    pub fn with_h_buff(mut self, h_buff: f32) -> Self {
        self.h_buff = h_buff.max(0.0);
        self
    }

    /// Atur jarak vertikal antar baris.
    pub fn with_v_buff(mut self, v_buff: f32) -> Self {
        self.v_buff = v_buff.max(0.0);
        self
    }

    /// Atur alignment sel dalam slot kolomnya.
    pub fn with_alignment(mut self, alignment: CellAlignment) -> Self {
        self.alignment = alignment;
        self
    }

    /// Atur warna isi sel.
    pub fn with_color(mut self, color: Rgba) -> Self {
        self.color = color;
        self
    }

    /// Tambahkan garis tepi luar (padanan `include_outer_lines=`).
    pub fn include_outer_lines(mut self, yes: bool) -> Self {
        self.include_outer_lines = yes;
        self
    }

    /// Atur gaya garis grid (warna & tebal).
    pub fn with_line_style(mut self, color: Rgba, width: f32) -> Self {
        self.line_color = color;
        self.line_width = width;
        self
    }
}

/// Renderer sel: string sel -> family VMobject ter-center di origin.
type CellRenderer<'a> = &'a dyn Fn(&str, Rgba) -> Result<VMobject, MathError>;

/// Garis grid lurus dengan gaya stroke tertentu (tanpa fill).
fn styled_line(a: Point3D, b: Point3D, color: Rgba, width: f32) -> VMobject {
    let mut v = line(a, b);
    v.stroke_color = color;
    v.stroke_width = width;
    v.stroke_opacity = 1.0;
    v.fill_opacity = 0.0;
    v
}

/// Bangun tabel dari sel yang sudah dirender:
/// 1. render tiap sel ter-center di origin,
/// 2. slot kolom selebar sel terlebar di kolom itu, slot baris
///    setinggi sel tertinggi di baris itu,
/// 3. slot disusun kiri->kanan / atas->bawah dengan jarak
///    `h_buff`/`v_buff`,
/// 4. sel ditempatkan di slotnya (alignment horizontal; vertikal
///    selalu center),
/// 5. garis grid di tengah celah antar slot (+ tepi luar opsional),
/// 6. grid sel ter-center di origin.
///
/// # Panics
/// Panik bila `rows` kosong, ada baris 0 kolom, atau baris tak
/// seragam — input program salah (padanan `TypeError` ManimCE).
fn build_table(
    rows_src: &[&[&str]],
    config: &TableConfig,
    render_cell: CellRenderer<'_>,
) -> Result<Table, MathError> {
    let n_rows = rows_src.len();
    assert!(n_rows >= 1, "Table butuh minimal 1 baris (dapat 0)");
    let n_cols = rows_src[0].len();
    assert!(n_cols >= 1, "Table butuh minimal 1 kolom (dapat 0)");
    for (i, row) in rows_src.iter().enumerate() {
        assert!(
            row.len() == n_cols,
            "Table harus persegi panjang: baris ke-{i} punya {} kolom, baris pertama {n_cols}",
            row.len()
        );
    }

    // 1) Render tiap sel sebagai family VMobject ter-center di origin.
    let mut cells: Vec<Vec<VMobject>> = Vec::with_capacity(n_rows);
    for row in rows_src {
        let mut rendered = Vec::with_capacity(n_cols);
        for src in *row {
            rendered.push(render_cell(src, config.color)?);
        }
        cells.push(rendered);
    }

    // 2) Ukuran slot per kolom/baris: lebar/tinggi sel terlebar.
    let mut col_w = vec![0.0f32; n_cols];
    let mut row_h = vec![0.0f32; n_rows];
    for (i, row) in cells.iter().enumerate() {
        for (j, cell) in row.iter().enumerate() {
            col_w[j] = col_w[j].max(cell.width());
            row_h[i] = row_h[i].max(cell.height());
        }
    }

    // 3) Center tiap slot: kolom kiri->kanan, baris atas->bawah,
    //    dengan jarak h_buff / v_buff antar slot.
    let mut slot_cx = Vec::with_capacity(n_cols);
    let mut x = 0.0f32;
    for w in &col_w {
        x += w / 2.0;
        slot_cx.push(x);
        x += w / 2.0 + config.h_buff;
    }
    let mut slot_cy = Vec::with_capacity(n_rows);
    let mut y = 0.0f32;
    for h in &row_h {
        y -= h / 2.0;
        slot_cy.push(y);
        y -= h / 2.0 + config.v_buff;
    }

    // 4) Tempatkan sel: center bbox sel -> center slot (offset
    //    alignment via lebar sel vs lebar slot; vertikal selalu center).
    for (i, row) in cells.iter_mut().enumerate() {
        for (j, cell) in row.iter_mut().enumerate() {
            let target_x = match config.alignment {
                CellAlignment::Left => slot_cx[j] - (col_w[j] - cell.width()) / 2.0,
                CellAlignment::Center => slot_cx[j],
                CellAlignment::Right => slot_cx[j] + (col_w[j] - cell.width()) / 2.0,
            };
            cell.move_to(Point3D::new(target_x, slot_cy[i], 0.0));
        }
    }

    // 5) Bbox grid sel — untuk centering & jangkauan garis.
    let grid_left = slot_cx[0] - col_w[0] / 2.0;
    let grid_right = slot_cx[n_cols - 1] + col_w[n_cols - 1] / 2.0;
    let grid_top = slot_cy[0] + row_h[0] / 2.0;
    let grid_bottom = slot_cy[n_rows - 1] - row_h[n_rows - 1] / 2.0;

    // 6) Garis grid — horizontal membentang melewati kiri/kanan grid
    //    sebanyak h_buff/2, vertikal melewati atas/bawah sebanyak
    //    v_buff/2 (seperti ManimCE) supaya garis tepi nyambung di
    //    sudut. Garis antar slot tepat di tengah celahnya.
    let span_l = grid_left - config.h_buff / 2.0;
    let span_r = grid_right + config.h_buff / 2.0;
    let span_t = grid_top + config.v_buff / 2.0;
    let span_b = grid_bottom - config.v_buff / 2.0;
    let (line_color, line_width) = (config.line_color, config.line_width);

    let mut h_children: Vec<VMobject> = Vec::new();
    let mut v_children: Vec<VMobject> = Vec::new();
    if config.include_outer_lines {
        // garis tepi dulu (atas/bawah, kiri/kanan) — tepat di bbox grid
        h_children.push(styled_line(
            Point3D::new(span_l, grid_top, 0.0),
            Point3D::new(span_r, grid_top, 0.0),
            line_color,
            line_width,
        ));
        h_children.push(styled_line(
            Point3D::new(span_l, grid_bottom, 0.0),
            Point3D::new(span_r, grid_bottom, 0.0),
            line_color,
            line_width,
        ));
        v_children.push(styled_line(
            Point3D::new(grid_left, span_b, 0.0),
            Point3D::new(grid_left, span_t, 0.0),
            line_color,
            line_width,
        ));
        v_children.push(styled_line(
            Point3D::new(grid_right, span_b, 0.0),
            Point3D::new(grid_right, span_t, 0.0),
            line_color,
            line_width,
        ));
    }
    // garis antar baris: tengah celah antara bbox baris i dan i+1
    h_children.extend((0..n_rows - 1).map(|i| {
        let y_mid = slot_cy[i] - row_h[i] / 2.0 - config.v_buff / 2.0;
        styled_line(
            Point3D::new(span_l, y_mid, 0.0),
            Point3D::new(span_r, y_mid, 0.0),
            line_color,
            line_width,
        )
    }));
    // garis antar kolom: tengah celah antara bbox kolom j dan j+1
    v_children.extend((0..n_cols - 1).map(|j| {
        let x_mid = slot_cx[j] + col_w[j] / 2.0 + config.h_buff / 2.0;
        styled_line(
            Point3D::new(x_mid, span_b, 0.0),
            Point3D::new(x_mid, span_t, 0.0),
            line_color,
            line_width,
        )
    }));

    // 7) Rakit family: garis dulu (digambar di bawah entri), entri
    //    sesudahnya, urutan row-major.
    let mut subs = vec![VMobject::vgroup(h_children), VMobject::vgroup(v_children)];
    for row in cells {
        subs.extend(row);
    }
    let mut vm = VMobject::vgroup(subs);

    // 8) Center grid sel di origin (garis simetris mengikuti).
    let center = Point3D::new(
        (grid_left + grid_right) / 2.0,
        (grid_top + grid_bottom) / 2.0,
        0.0,
    );
    vm.shift(-center);

    Ok(Table {
        vm,
        rows: n_rows,
        cols: n_cols,
    })
}

/// Mobject tabel sel teks biasa — padanan `Table` ManimCE dengan sel
/// teks (di sini via [`TextRenderer`], tanpa LaTeX engine eksternal).
///
/// Garis antar baris/kolom selalu digambar; aktifkan garis tepi luar
/// lewat [`TableConfig::include_outer_lines`]. Sel string kosong
/// menjadi entri berukuran nol.
///
/// Contoh dengan konfigurasi:
/// ```
/// use remanim_math::{CellAlignment, Table, TableConfig, TextRenderer};
///
/// let config = TableConfig::new()
///     .with_h_buff(0.6)
///     .with_alignment(CellAlignment::Left)
///     .include_outer_lines(true);
/// let table = Table::with_config(&[&["a", "b"], &["c", "d"]], config).unwrap();
/// assert_eq!(table.get_horizontal_lines().submobjects.len(), 3);
/// ```
#[derive(Debug, Clone)]
pub struct Table {
    /// Family lengkap tabel: `[h_lines, v_lines, entry(0,0), ...]`.
    pub vm: VMobject,
    rows: usize,
    cols: usize,
}

impl Table {
    /// Tabel teks dengan konfigurasi default.
    ///
    /// # Panics
    /// Panik bila `rows` kosong atau baris tak seragam — lihat
    /// [`build_table`].
    pub fn new(rows: &[&[&str]]) -> Result<Self, MathError> {
        Self::with_config(rows, TableConfig::default())
    }

    /// Tabel teks dengan renderer kustom (font / ukuran / line
    /// spacing via [`TextRenderer`]) dan konfigurasi layout default.
    pub fn with_renderer(rows: &[&[&str]], renderer: &TextRenderer) -> Result<Self, MathError> {
        Self::with_renderer_and_config(rows, renderer, TableConfig::default())
    }

    /// Tabel teks dengan konfigurasi layout penuh (font default).
    pub fn with_config(rows: &[&[&str]], config: TableConfig) -> Result<Self, MathError> {
        Self::with_renderer_and_config(rows, &TextRenderer::with_default_font(), config)
    }

    /// Tabel teks dengan renderer DAN konfigurasi kustom.
    pub fn with_renderer_and_config(
        rows: &[&[&str]],
        renderer: &TextRenderer,
        config: TableConfig,
    ) -> Result<Self, MathError> {
        let render_cell = |src: &str, color: Rgba| -> Result<VMobject, MathError> {
            Ok(renderer.render_family(src, color))
        };
        build_table(rows, &config, &render_cell)
    }

    /// Jumlah baris.
    pub fn rows(&self) -> usize {
        self.rows
    }

    /// Jumlah kolom.
    pub fn cols(&self) -> usize {
        self.cols
    }

    /// Sel-sel (entri) row-major — dua submobject garis dilewati.
    fn entries(&self) -> &[VMobject] {
        &self.vm.submobjects[2..]
    }

    /// Semua entri flat row-major — padanan `get_entries()` ManimCE.
    pub fn get_entries(&self) -> Vec<&VMobject> {
        self.entries().iter().collect()
    }

    /// Entri di posisi `(row, col)` — 0-indexed. `None` di luar grid.
    pub fn get_cell(&self, row: usize, col: usize) -> Option<&VMobject> {
        if row >= self.rows || col >= self.cols {
            return None;
        }
        self.entries().get(row * self.cols + col)
    }

    /// Satu VMobject group per baris (family sel digabung) — padanan
    /// `get_rows()` ManimCE; berguna untuk highlight baris.
    pub fn get_rows(&self) -> Vec<VMobject> {
        (0..self.rows)
            .map(|r| VMobject::vgroup(self.entries()[r * self.cols..(r + 1) * self.cols].to_vec()))
            .collect()
    }

    /// Satu VMobject group per kolom — padanan `get_columns()`
    /// ManimCE; berguna untuk highlight kolom.
    pub fn get_columns(&self) -> Vec<VMobject> {
        let entries = self.entries();
        (0..self.cols)
            .map(|c| {
                VMobject::vgroup(
                    (c..entries.len())
                        .step_by(self.cols)
                        .map(|i| entries[i].clone())
                        .collect(),
                )
            })
            .collect()
    }

    /// Grup garis horizontal (submobject pertama) — padanan
    /// `self.horizontal_lines` ManimCE.
    pub fn get_horizontal_lines(&self) -> VMobject {
        self.vm.submobjects[0].clone()
    }

    /// Grup garis vertikal (submobject kedua) — padanan
    /// `self.vertical_lines` ManimCE.
    pub fn get_vertical_lines(&self) -> VMobject {
        self.vm.submobjects[1].clone()
    }

    /// Ambil VMobject (untuk scene.add / animasi).
    pub fn into_vmobject(self) -> VMobject {
        self.vm
    }
}

/// Mobject tabel sel LaTeX — padanan `MathTable` ManimCE (`Table`
/// dengan `elements_mobject=MathTex`). Tiap sel diparse sebagai
/// LaTeX-subset via [`MathTex`]; sel invalid mengembalikan `Err`
/// (padanan kegagalan kompilasi LaTeX), sel kosong menjadi entri
/// berukuran nol.
///
/// Contoh:
/// ```
/// use remanim_math::MathTable;
///
/// let table = MathTable::new(&[&["x", "f(x)"], &["0", "1"]]).unwrap();
/// assert_eq!(table.get_entries().len(), 4);
/// assert!(MathTable::new(&[&[r"\unknowncmd"]]).is_err());
/// ```
#[derive(Debug, Clone)]
pub struct MathTable {
    /// Tabel inti — tiap sel berupa family glyph MathTex.
    pub table: Table,
}

impl MathTable {
    /// Tabel LaTeX dengan konfigurasi default.
    pub fn new(rows: &[&[&str]]) -> Result<Self, MathError> {
        Self::with_config(rows, TableConfig::default())
    }

    /// Tabel LaTeX dengan konfigurasi layout penuh.
    ///
    /// # Panics
    /// Sama seperti [`Table::with_config`] (lewat [`build_table`]).
    pub fn with_config(rows: &[&[&str]], config: TableConfig) -> Result<Self, MathError> {
        let render_cell = |src: &str, color: Rgba| MathTex::with_color(src, color).map(|m| m.vm);
        Ok(Self {
            table: build_table(rows, &config, &render_cell)?,
        })
    }

    /// Tabel LaTeX dengan ukuran em kustom (padanan `font_size=`
    /// ManimCE).
    pub fn with_font_size(rows: &[&[&str]], font_size: f32) -> Result<Self, MathError> {
        let render_cell = |src: &str, color: Rgba| {
            MathTex::with_font_size(src, font_size, color).map(|m| m.vm)
        };
        Ok(Self {
            table: build_table(rows, &TableConfig::default(), &render_cell)?,
        })
    }

    /// Jumlah baris.
    pub fn rows(&self) -> usize {
        self.table.rows()
    }

    /// Jumlah kolom.
    pub fn cols(&self) -> usize {
        self.table.cols()
    }

    /// Semua entri flat row-major — padanan `get_entries()` ManimCE.
    pub fn get_entries(&self) -> Vec<&VMobject> {
        self.table.get_entries()
    }

    /// Entri di posisi `(row, col)` — 0-indexed. `None` di luar grid.
    pub fn get_cell(&self, row: usize, col: usize) -> Option<&VMobject> {
        self.table.get_cell(row, col)
    }

    /// Satu VMobject group per baris — padanan `get_rows()` ManimCE.
    pub fn get_rows(&self) -> Vec<VMobject> {
        self.table.get_rows()
    }

    /// Satu VMobject group per kolom — padanan `get_columns()`.
    pub fn get_columns(&self) -> Vec<VMobject> {
        self.table.get_columns()
    }

    /// Grup garis horizontal — padanan `self.horizontal_lines`.
    pub fn get_horizontal_lines(&self) -> VMobject {
        self.table.get_horizontal_lines()
    }

    /// Grup garis vertikal — padanan `self.vertical_lines`.
    pub fn get_vertical_lines(&self) -> VMobject {
        self.table.get_vertical_lines()
    }

    /// Ambil [`Table`] intinya (semua accessor tersedia di sana).
    pub fn into_table(self) -> Table {
        self.table
    }

    /// Ambil VMobject (untuk scene.add / animasi).
    pub fn into_vmobject(self) -> VMobject {
        self.table.into_vmobject()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn builtin() -> TextRenderer {
        TextRenderer::builtin_only()
    }

    fn approx(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-4
    }

    /// Bbox grid sel (union bbox semua entri — garis tak terhitung).
    fn grid_bbox(t: &Table) -> (Point3D, Point3D) {
        let mut min = Point3D::new(f32::MAX, f32::MAX, 0.0);
        let mut max = Point3D::new(f32::MIN, f32::MIN, 0.0);
        for e in t.get_entries() {
            let (emin, emax) = e.bounding_box().unwrap();
            min = min.min(emin);
            max = max.max(emax);
        }
        (min, max)
    }

    // ------------------------------------------------------------------
    // Table teks
    // ------------------------------------------------------------------

    #[test]
    fn table_1x1_minimal() {
        let t = Table::with_renderer(&[&["A"]], &builtin()).unwrap();
        assert_eq!(t.rows(), 1);
        assert_eq!(t.cols(), 1);
        assert_eq!(t.get_entries().len(), 1);
        // submobject: [h_lines, v_lines, entry]
        assert_eq!(t.vm.submobjects.len(), 3);
        // 1x1 tanpa tepi luar: tidak ada garis sama sekali
        assert_eq!(t.get_horizontal_lines().submobjects.len(), 0);
        assert_eq!(t.get_vertical_lines().submobjects.len(), 0);
        // sel ter-center di origin, dirender sebagai family glyph
        let cell = t.get_cell(0, 0).unwrap();
        let c = cell.center();
        assert!(c.length() < 1e-4, "entry center = {:?}", c);
        assert!(cell.family_curve_count() > 0);
    }

    #[test]
    fn table_3x2_counts_and_accessors() {
        let t = Table::with_renderer(
            &[&["A", "BB"], &["CCC", "D"], &["EE", "FFF"]],
            &builtin(),
        )
        .unwrap();
        assert_eq!(t.rows(), 3);
        assert_eq!(t.cols(), 2);
        assert_eq!(t.get_entries().len(), 6);
        // [h_lines, v_lines, 6 entri]
        assert_eq!(t.vm.submobjects.len(), 8);
        // garis internal: 2 horizontal (antar 3 baris), 1 vertikal
        assert_eq!(t.get_horizontal_lines().submobjects.len(), 2);
        assert_eq!(t.get_vertical_lines().submobjects.len(), 1);
        // get_rows / get_columns: 3 grup x 2 sel, 2 grup x 3 sel
        let rows = t.get_rows();
        assert_eq!(rows.len(), 3);
        assert!(rows.iter().all(|r| r.submobjects.len() == 2));
        let cols = t.get_columns();
        assert_eq!(cols.len(), 2);
        assert!(cols.iter().all(|c| c.submobjects.len() == 3));
        // get_cell 0-indexed; None di luar grid
        assert!(t.get_cell(2, 1).is_some());
        assert!(t.get_cell(3, 0).is_none());
        assert!(t.get_cell(0, 2).is_none());
        // entri ke-5 row-major == get_cell(2, 1)
        let last = t.get_entries()[5].center();
        let cell = t.get_cell(2, 1).unwrap().center();
        assert!(approx(last.x, cell.x) && approx(last.y, cell.y));
    }

    #[test]
    fn table_cells_share_row_and_column_centers() {
        let t = Table::with_renderer(
            &[&["A", "BB"], &["CCC", "D"], &["EE", "FFF"]],
            &builtin(),
        )
        .unwrap();
        // sel satu baris berbagi center y (vertikal selalu center)
        for r in 0..3 {
            let y = t.get_cell(r, 0).unwrap().center().y;
            let yc = t.get_cell(r, 1).unwrap().center().y;
            assert!(approx(y, yc), "baris {r}: {y} vs {yc}");
        }
        // sel satu kolom berbagi center x (default alignment Center)
        for c in 0..2 {
            let x = t.get_cell(0, c).unwrap().center().x;
            for r in 1..3 {
                let xc = t.get_cell(r, c).unwrap().center().x;
                assert!(approx(x, xc), "kolom {c}: {x} vs {xc}");
            }
        }
    }

    #[test]
    fn table_alignment_variants() {
        let rows: &[&[&str]] = &[&["A", "panjangsekali"], &["BBBBBB", "x"]];
        let left = Table::with_config(
            rows,
            TableConfig::new().with_alignment(CellAlignment::Left),
        )
        .unwrap();
        let right = Table::with_config(
            rows,
            TableConfig::new().with_alignment(CellAlignment::Right),
        )
        .unwrap();
        let center = Table::new(rows).unwrap();

        // Left: tepi kiri sel satu kolom rata
        for c in 0..2 {
            let l0 = left.get_cell(0, c).unwrap().bounding_box().unwrap().0.x;
            let l1 = left.get_cell(1, c).unwrap().bounding_box().unwrap().0.x;
            assert!(approx(l0, l1), "kolom {c} left: {l0} vs {l1}");
        }
        // Right: tepi kanan sel satu kolom rata
        for c in 0..2 {
            let r0 = right.get_cell(0, c).unwrap().bounding_box().unwrap().1.x;
            let r1 = right.get_cell(1, c).unwrap().bounding_box().unwrap().1.x;
            assert!(approx(r0, r1), "kolom {c} right: {r0} vs {r1}");
        }
        // Center berbeda dari Left untuk sel lebih sempit dari kolomnya
        let cl = center.get_cell(0, 0).unwrap().center().x;
        let ll = left.get_cell(0, 0).unwrap().center().x;
        assert!((cl - ll).abs() > 1e-3, "center {cl} vs left {ll}");
    }

    #[test]
    fn table_line_geometry_spans_grid() {
        let (h_buff, v_buff) = (0.4f32, 0.5f32);
        let config = TableConfig::new().with_h_buff(h_buff).with_v_buff(v_buff);
        let t =
            Table::with_renderer_and_config(&[&["A", "BB"], &["CCC", "D"], &["EE", "F"]], &builtin(), config)
                .unwrap();
        let (min, max) = grid_bbox(&t);

        // setiap garis horizontal datar, membentang grid ± h_buff/2
        for h in t.get_horizontal_lines().submobjects {
            let cu = &h.curves()[0];
            assert!(approx(cu.p0.y, cu.p3.y), "garis horizontal harus datar");
            assert!(approx(cu.p0.x, min.x - h_buff / 2.0), "p0.x = {}", cu.p0.x);
            assert!(approx(cu.p3.x, max.x + h_buff / 2.0), "p3.x = {}", cu.p3.x);
        }
        // setiap garis vertikal tegak, membentang grid ± v_buff/2
        // (line() dibangun dari bawah ke atas: p0 = ujung bawah)
        for v in t.get_vertical_lines().submobjects {
            let cu = &v.curves()[0];
            assert!(approx(cu.p0.x, cu.p3.x), "garis vertikal harus tegak");
            assert!(approx(cu.p0.y, min.y - v_buff / 2.0), "p0.y = {}", cu.p0.y);
            assert!(approx(cu.p3.y, max.y + v_buff / 2.0), "p3.y = {}", cu.p3.y);
        }
        // garis antar baris tepat di celah antara bbox baris i dan i+1
        let rows_g = t.get_rows();
        for (i, gap_line) in t.get_horizontal_lines().submobjects.iter().enumerate() {
            let y = gap_line.curves()[0].p0.y;
            let bottom_i = rows_g[i].bounding_box().unwrap().0.y;
            let top_next = rows_g[i + 1].bounding_box().unwrap().1.y;
            assert!(
                y < bottom_i && y > top_next,
                "garis y={y} harus di celah ({top_next}, {bottom_i})"
            );
        }
    }

    #[test]
    fn table_include_outer_lines_toggles_count() {
        let rows: &[&[&str]] = &[&["A", "BB"], &["C", "DD"], &["E", "FF"]];
        let plain = Table::with_renderer(rows, &builtin()).unwrap();
        let outer = Table::with_renderer_and_config(
            rows,
            &builtin(),
            TableConfig::new().include_outer_lines(true),
        )
        .unwrap();
        assert_eq!(plain.get_horizontal_lines().submobjects.len(), 2);
        assert_eq!(plain.get_vertical_lines().submobjects.len(), 1);
        assert_eq!(outer.get_horizontal_lines().submobjects.len(), 4);
        assert_eq!(outer.get_vertical_lines().submobjects.len(), 3);

        // garis tepi luar tepat di bbox grid sel, tapi tetap
        // membentang melewati tepi (± buff/2)
        let (min, max) = grid_bbox(&outer);
        let top = outer.get_horizontal_lines().submobjects[0].curves()[0];
        assert!(approx(top.p0.y, max.y) && approx(top.p3.y, max.y));
        assert!(top.p0.x < min.x && top.p3.x > max.x);
        let bottom = outer.get_horizontal_lines().submobjects[1].curves()[0];
        assert!(approx(bottom.p0.y, min.y) && approx(bottom.p3.y, min.y));
        let left = outer.get_vertical_lines().submobjects[0].curves()[0];
        assert!(approx(left.p0.x, min.x) && approx(left.p3.x, min.x));
        assert!(left.p0.y < min.y && left.p3.y > max.y);
        let right = outer.get_vertical_lines().submobjects[1].curves()[0];
        assert!(approx(right.p0.x, max.x) && approx(right.p3.x, max.x));
    }

    #[test]
    fn table_buff_gap_between_cells() {
        // tabel 1 kolom: jarak bbox antar baris == v_buff persis
        let t = Table::with_renderer_and_config(
            &[&["A"], &["BBB"], &["CCCCC"]],
            &builtin(),
            TableConfig::new().with_v_buff(0.7),
        )
        .unwrap();
        let rows = t.get_rows();
        for i in 0..2 {
            let bottom = rows[i].bounding_box().unwrap().0.y;
            let top = rows[i + 1].bounding_box().unwrap().1.y;
            assert!(approx(bottom - top, 0.7), "gap vertikal = {}", bottom - top);
        }
        // tabel 1 baris: jarak bbox antar kolom == h_buff persis
        let t = Table::with_renderer_and_config(
            &[&["A", "BBB", "CCCCC"]],
            &builtin(),
            TableConfig::new().with_h_buff(0.9),
        )
        .unwrap();
        let cols = t.get_columns();
        for j in 0..2 {
            let right = cols[j].bounding_box().unwrap().1.x;
            let left = cols[j + 1].bounding_box().unwrap().0.x;
            assert!(approx(left - right, 0.9), "gap horizontal = {}", left - right);
        }
    }

    #[test]
    fn table_centered_at_origin() {
        let t = Table::with_renderer(&[&["AAA", "B"], &["C", "DDDDD"]], &builtin()).unwrap();
        let c = t.vm.center();
        assert!(c.length() < 1e-4, "center = {:?}", c);
    }

    #[test]
    fn table_layout_is_deterministic() {
        let rows: &[&[&str]] = &[&["x", "yy"], &["zzz", "w"]];
        let a = Table::with_renderer(rows, &builtin()).unwrap();
        let b = Table::with_renderer(rows, &builtin()).unwrap();
        for (ea, eb) in a.get_entries().iter().zip(b.get_entries().iter()) {
            let ca = ea.center();
            let cb = eb.center();
            assert_eq!(ca.x, cb.x);
            assert_eq!(ca.y, cb.y);
        }
        assert_eq!(a.vm.width(), b.vm.width());
        assert_eq!(a.vm.height(), b.vm.height());
    }

    #[test]
    fn table_config_styles_apply() {
        let config = TableConfig::new()
            .with_color(Rgba::BLUE)
            .include_outer_lines(true)
            .with_line_style(Rgba::YELLOW, 2.5);
        let t =
            Table::with_renderer_and_config(&[&["A"], &["B"]], &builtin(), config).unwrap();
        // warna fill sel diteruskan ke glyph
        let glyph = &t.get_cell(0, 0).unwrap().submobjects[0];
        assert!((glyph.fill_color.r - 0.3).abs() < 1e-6);
        assert!((glyph.fill_color.b - 1.0).abs() < 1e-6);
        // garis pakai warna/tebal kustom, tanpa fill
        let h = &t.get_horizontal_lines().submobjects[0];
        assert!((h.stroke_width - 2.5).abs() < 1e-6);
        assert!((h.stroke_color.r - 1.0).abs() < 1e-6);
        assert!((h.stroke_color.b - 0.2).abs() < 1e-6);
        assert!((h.fill_opacity - 0.0).abs() < 1e-6);
    }

    #[test]
    fn table_empty_text_cell_is_zero_size() {
        let t = Table::with_renderer(&[&["a", ""]], &builtin()).unwrap();
        let empty = t.get_cell(0, 1).unwrap();
        assert_eq!(empty.num_curves(), 0);
        assert_eq!(empty.width(), 0.0);
        assert!(t.get_cell(0, 0).unwrap().family_curve_count() > 0);
    }

    #[test]
    fn table_into_vmobject_draws_lines_first() {
        let t = Table::with_renderer(&[&["A", "B"], &["C", "D"]], &builtin()).unwrap();
        let vm = t.into_vmobject();
        // [h_lines, v_lines, 4 entri] — garis dulu (di bawah entri)
        assert_eq!(vm.submobjects.len(), 6);
        assert!((vm.submobjects[0].fill_opacity - 0.0).abs() < 1e-6);
        // fill solid ada di glyph anak entri, bukan di group parent
        let glyph = &vm.submobjects[2].submobjects[0];
        assert!((glyph.fill_opacity - 1.0).abs() < 1e-6);
        assert!(vm.family_curve_count() > 0);
    }

    #[test]
    #[should_panic(expected = "minimal 1 baris")]
    fn table_empty_rows_panics() {
        let _ = Table::with_renderer(&[], &builtin());
    }

    #[test]
    #[should_panic(expected = "persegi panjang")]
    fn table_ragged_rows_panics() {
        let _ = Table::with_renderer(&[&["A", "B"], &["C"]], &builtin());
    }

    // ------------------------------------------------------------------
    // MathTable
    // ------------------------------------------------------------------

    #[test]
    fn math_table_renders_and_accessors() {
        let t = MathTable::new(&[&["x^2", r"\frac{a}{b}"], &["1", "2"]]).unwrap();
        assert_eq!(t.rows(), 2);
        assert_eq!(t.cols(), 2);
        assert_eq!(t.get_entries().len(), 4);
        // tiap sel terisi glyph hasil parse LaTeX
        for e in t.get_entries() {
            assert!(e.family_curve_count() > 0);
        }
        // garis internal grid 2x2: 1 horizontal, 1 vertikal
        assert_eq!(t.get_horizontal_lines().submobjects.len(), 1);
        assert_eq!(t.get_vertical_lines().submobjects.len(), 1);
        // grid ter-center di origin
        let c = t.table.vm.center();
        assert!(c.length() < 1e-4, "center = {:?}", c);
        // sel satu baris berbagi center y
        let y0 = t.get_cell(0, 0).unwrap().center().y;
        let y1 = t.get_cell(0, 1).unwrap().center().y;
        assert!(approx(y0, y1), "{y0} vs {y1}");
    }

    #[test]
    fn math_table_error_propagates() {
        // sel LaTeX invalid -> Err (bukan di-skip)
        assert!(MathTable::new(&[&[r"\unknowncmd"]]).is_err());
        assert!(MathTable::new(&[&["ok", r"\badcmd"]]).is_err());
        assert!(
            MathTable::with_config(
                &[&["x"]],
                TableConfig::new().include_outer_lines(true),
            )
            .is_ok()
        );
    }

    #[test]
    fn math_table_empty_cell_is_zero_size() {
        // sel string kosong valid: entri berukuran nol, tanpa error
        let t = MathTable::new(&[&["a", ""]]).unwrap();
        let empty = t.get_cell(0, 1).unwrap();
        assert_eq!(empty.num_curves(), 0);
        assert_eq!(empty.width(), 0.0);
        assert!(t.get_cell(0, 0).unwrap().family_curve_count() > 0);
    }

    #[test]
    fn math_table_font_size_scales() {
        let small = MathTable::with_font_size(&[&["x^2 + y"]], 0.3).unwrap();
        let big = MathTable::with_font_size(&[&["x^2 + y"]], 1.0).unwrap();
        let ws = small.get_cell(0, 0).unwrap().width();
        let wb = big.get_cell(0, 0).unwrap().width();
        assert!(wb > ws * 2.0, "{wb} vs {ws}");
    }

    #[test]
    fn math_table_outer_lines() {
        let t = MathTable::with_config(
            &[&["a", "b"], &["c", "d"]],
            TableConfig::new().include_outer_lines(true),
        )
        .unwrap();
        assert_eq!(t.get_horizontal_lines().submobjects.len(), 3);
        assert_eq!(t.get_vertical_lines().submobjects.len(), 3);
    }

    #[test]
    fn math_table_into_vmobject() {
        let t = MathTable::new(&[&["x"]]).unwrap();
        let vm = t.into_vmobject();
        assert_eq!(vm.submobjects.len(), 3);
        assert!(vm.family_curve_count() > 0);
        let t = MathTable::new(&[&["a", "b"]]).unwrap().into_table();
        assert_eq!(t.rows(), 1);
        assert_eq!(t.cols(), 2);
    }
}
