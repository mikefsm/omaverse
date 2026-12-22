//! Printing on a Mac, through the Mac's own print panel.
//!
//! GTK has no print panel of the Mac's: what it puts up there is the one it
//! draws itself for Linux, which looks nothing like the rest of the system.
//! So the page, already set as a PDF, is handed to PDFKit, which makes the
//! print job, and AppKit shows the panel every other program shows.

use objc2::{AllocAnyThread, MainThreadMarker};
use objc2_app_kit::NSPrintInfo;
use objc2_foundation::{NSString, NSURL};
use objc2_pdf_kit::{PDFDocument, PDFPrintScalingMode};
use std::path::Path;

/// Show the print panel for the PDF at `path`, and wait for it. `Ok(true)` is
/// a job sent to the printer; `Ok(false)` is the panel closed without one.
pub fn print(path: &Path, title: &str) -> Result<bool, String> {
    let mtm = MainThreadMarker::new().ok_or("printing was asked for off the main thread")?;
    let url = NSURL::fileURLWithPath(&NSString::from_str(&path.to_string_lossy()));
    // SAFETY: the URL is a valid file URL, and nil is handled as a failure.
    let doc = unsafe { PDFDocument::initWithURL(PDFDocument::alloc(), &url) }
        .ok_or("the page set for printing could not be read back")?;
    let info = NSPrintInfo::sharedPrintInfo();
    // The page was set for the paper chosen; if the printer's is smaller it
    // is brought down to fit, and a page on its side is turned to suit.
    // SAFETY: called on the main thread with a valid print info.
    let job = unsafe {
        doc.printOperationForPrintInfo_scalingMode_autoRotate(
            Some(&info),
            PDFPrintScalingMode::PageScaleDownToFit,
            true,
            mtm,
        )
    }
    .ok_or("the Mac would not make a print job of the page")?;
    job.setJobTitle(Some(&NSString::from_str(title)));
    job.setShowsPrintPanel(true);
    Ok(job.runOperation())
}
