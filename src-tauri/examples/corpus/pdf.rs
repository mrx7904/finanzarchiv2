//! The PDFs of the corpus: pages of texts in Helvetica, a page rendered as a scan, a Factur-X attached.

use finanzarchiv2_lib::pdf::Pdfium;
use lopdf::content::{Content, Operation};
use lopdf::{Document, Object, ObjectId, Stream, StringFormat, dictionary};
use pdfium_render::prelude::PdfRenderConfig;

/// An A4 page in PDF points.
const A4_WIDTH: i64 = 595;
const A4_HEIGHT: i64 = 842;
/// The width in pixels a page is rendered at before it is stored as a scan.
const SCAN_WIDTH: i32 = 1240;
const JPEG_QUALITY: u8 = 80;

/// One text at a place on the page, in points from the lower left corner.
pub struct Text {
    x: i64,
    y: i64,
    size: i64,
    text: String,
}

pub fn text(x: i64, y: i64, size: i64, words: impl Into<String>) -> Text {
    Text {
        x,
        y,
        size,
        text: words.into(),
    }
}

/// A PDF of A4 pages, each with its texts, in Helvetica with WinAnsi encoding so umlauts survive.
pub fn pages_pdf(pages: &[Vec<Text>]) -> Document {
    let mut doc = Document::with_version("1.7");
    let pages_id = doc.new_object_id();
    let font = doc.add_object(dictionary! {
        "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica", "Encoding" => "WinAnsiEncoding",
    });
    let resources = doc.add_object(dictionary! { "Font" => dictionary! { "F1" => font } });
    let mut kids: Vec<Object> = Vec::new();
    for texts in pages {
        let content = doc.add_object(Stream::new(
            dictionary! {},
            Content {
                operations: operations_of(texts),
            }
            .encode()
            .unwrap_or_default(),
        ));
        kids.push(page_of(&mut doc, pages_id, content));
    }
    close(&mut doc, pages_id, resources, kids);
    doc
}

fn operations_of(texts: &[Text]) -> Vec<Operation> {
    let mut operations = Vec::new();
    for item in texts {
        operations.extend([
            Operation::new("BT", vec![]),
            Operation::new("Tf", vec!["F1".into(), item.size.into()]),
            Operation::new("Td", vec![item.x.into(), item.y.into()]),
            Operation::new(
                "Tj",
                vec![Object::String(latin1(&item.text), StringFormat::Literal)],
            ),
            Operation::new("ET", vec![]),
        ]);
    }
    operations
}

fn latin1(text: &str) -> Vec<u8> {
    text.chars()
        .map(|c| u8::try_from(u32::from(c)).unwrap_or(b'?'))
        .collect()
}

fn page_of(doc: &mut Document, pages_id: ObjectId, content: ObjectId) -> Object {
    doc.add_object(dictionary! { "Type" => "Page", "Parent" => pages_id, "Contents" => content })
        .into()
}

/// Adds the tree of the pages, the catalog and the ID of the trailer, the same for every seed.
fn close(doc: &mut Document, pages_id: ObjectId, resources: ObjectId, kids: Vec<Object>) {
    let count = i64::try_from(kids.len()).unwrap_or(1);
    doc.objects.insert(
        pages_id,
        Object::Dictionary(dictionary! {
            "Type" => "Pages", "Kids" => kids, "Count" => count, "Resources" => resources,
            "MediaBox" => vec![0.into(), 0.into(), A4_WIDTH.into(), A4_HEIGHT.into()],
        }),
    );
    let catalog = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages_id });
    doc.trailer.set("Root", catalog);
    let id = Object::String(b"finanzarchiv2-corpus".to_vec(), StringFormat::Hexadecimal);
    doc.trailer.set("ID", vec![id.clone(), id]);
}

pub fn bytes(mut doc: Document) -> Vec<u8> {
    let mut out = Vec::new();
    if doc.save_to(&mut out).is_err() {
        panic!("a generated PDF could not be written");
    }
    out
}

/// The page of a text PDF as a JPEG inside a PDF of its own: a scan without a text layer.
pub fn scanned(pdfium: &Pdfium, page_pdf: &[u8]) -> Vec<u8> {
    let rendered = pdfium
        .load_pdf_from_byte_slice(page_pdf, None)
        .and_then(|document| {
            document
                .pages()
                .get(0)?
                .render_with_config(&PdfRenderConfig::new().set_target_width(SCAN_WIDTH))?
                .as_image()
        })
        .unwrap_or_else(|_| panic!("the page could not be rendered for a scan"))
        .to_rgb8();
    let (width, height) = rendered.dimensions();
    let mut jpeg = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, JPEG_QUALITY)
        .encode_image(&rendered)
        .unwrap_or_else(|_| panic!("the scan could not be encoded"));
    let mut doc = Document::with_version("1.7");
    let pages_id = doc.new_object_id();
    let picture = doc.add_object(Stream::new(
        dictionary! {
            "Type" => "XObject", "Subtype" => "Image", "Width" => i64::from(width), "Height" => i64::from(height),
            "ColorSpace" => "DeviceRGB", "BitsPerComponent" => 8, "Filter" => "DCTDecode",
        },
        jpeg,
    ));
    let resources = doc.add_object(dictionary! { "XObject" => dictionary! { "Im1" => picture } });
    let operations = vec![
        Operation::new("q", vec![]),
        Operation::new(
            "cm",
            vec![
                A4_WIDTH.into(),
                0.into(),
                0.into(),
                A4_HEIGHT.into(),
                0.into(),
                0.into(),
            ],
        ),
        Operation::new("Do", vec!["Im1".into()]),
        Operation::new("Q", vec![]),
    ];
    let content = doc.add_object(Stream::new(
        dictionary! {},
        Content { operations }.encode().unwrap_or_default(),
    ));
    let kids = vec![page_of(&mut doc, pages_id, content)];
    close(&mut doc, pages_id, resources, kids);
    bytes(doc)
}

/// The XML goes where a ZUGFeRD invoice carries its data for machines: the embedded file `factur-x.xml`, named in `AF`.
/// Whether it was attached: a document without a catalog cannot take it.
pub fn attach_factur_x(doc: &mut Document, xml: &str) -> bool {
    let file = doc.add_object(Stream::new(
        dictionary! { "Type" => "EmbeddedFile", "Subtype" => "text#2Fxml" },
        xml.as_bytes().to_vec(),
    ));
    let spec = doc.add_object(dictionary! {
        "Type" => "Filespec", "F" => Object::string_literal("factur-x.xml"), "UF" => Object::string_literal("factur-x.xml"),
        "AFRelationship" => "Data", "EF" => dictionary! { "F" => file },
    });
    let names = dictionary! { "EmbeddedFiles" => dictionary! { "Names" => vec![Object::string_literal("factur-x.xml"), spec.into()] } };
    let Ok(catalog) = doc.catalog_mut() else {
        return false;
    };
    catalog.set("Names", names);
    catalog.set("AF", vec![spec.into()]);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_factur_x_is_attached_to_a_document_of_pages() {
        let mut doc = pages_pdf(&[vec![text(60, 780, 10, "Rechnung")]]);
        assert!(attach_factur_x(&mut doc, "<rsm:CrossIndustryInvoice/>"));
    }

    #[test]
    fn a_document_without_a_catalog_says_its_factur_x_was_not_attached() {
        let mut doc = Document::new();
        assert!(!attach_factur_x(&mut doc, "<rsm:CrossIndustryInvoice/>"));
    }
}
