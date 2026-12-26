//! A PDF whose pages are one JPEG each, as large as the paper was.

use std::fmt::Write;

#[derive(Default)]
pub struct Document {
    /// Numbered from 3: the first two are the catalogue and the list of pages.
    objects: Vec<Vec<u8>>,
    pages: Vec<usize>,
}

impl Document {
    fn put(&mut self, head: String, stream: Option<&[u8]>) -> usize {
        let mut object = head.into_bytes();
        if let Some(stream) = stream {
            object.extend_from_slice(b"\nstream\n");
            object.extend_from_slice(stream);
            object.extend_from_slice(b"\nendstream");
        }
        self.objects.push(object);
        self.objects.len() + 2
    }

    pub fn add(&mut self, jpeg: &[u8], width: u32, height: u32, colour: bool, resolution: f64) {
        let space = if colour { "/DeviceRGB" } else { "/DeviceGray" };
        let picture = self.put(
            format!("<< /Type /XObject /Subtype /Image /Width {width} /Height {height} /ColorSpace {space} /BitsPerComponent 8 /Filter /DCTDecode /Length {} >>", jpeg.len()),
            Some(jpeg),
        );
        let (wide, high) = (f64::from(width) * 72.0 / resolution, f64::from(height) * 72.0 / resolution);
        let drawing = format!("q {wide:.2} 0 0 {high:.2} 0 0 cm /P Do Q");
        let drawing = self.put(format!("<< /Length {} >>", drawing.len()), Some(drawing.as_bytes()));
        let page = self.put(
            format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {wide:.2} {high:.2}] /Resources << /XObject << /P {picture} 0 R >> >> /Contents {drawing} 0 R >>"),
            None,
        );
        self.pages.push(page);
    }

    pub fn finish(self) -> Vec<u8> {
        let kids: Vec<_> = self.pages.iter().map(|page| format!("{page} 0 R")).collect();
        let first = [
            b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
            format!("<< /Type /Pages /Count {} /Kids [{}] >>", kids.len(), kids.join(" ")).into_bytes(),
        ];
        let mut file = b"%PDF-1.4\n%\xe2\xe3\xcf\xd3\n".to_vec();
        let mut table = String::from("0000000000 65535 f \n");
        let mut count = 1;
        for object in first.into_iter().chain(self.objects) {
            let _ = writeln!(table, "{:010} 00000 n ", file.len());
            file.extend_from_slice(format!("{count} 0 obj\n").as_bytes());
            file.extend_from_slice(&object);
            file.extend_from_slice(b"\nendobj\n");
            count += 1;
        }
        let start = file.len();
        file.extend_from_slice(format!("xref\n0 {count}\n{table}trailer\n<< /Size {count} /Root 1 0 R >>\nstartxref\n{start}\n%%EOF\n").as_bytes());
        file
    }
}
