package dev.dnddm.player;

import android.app.NativeActivity;
import android.content.ClipData;
import android.content.Intent;
import android.database.Cursor;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.graphics.Matrix;
import android.media.ExifInterface;
import android.net.Uri;
import android.os.Bundle;
import android.os.CancellationSignal;
import android.os.Handler;
import android.os.Looper;
import android.os.ParcelFileDescriptor;
import android.print.PageRange;
import android.print.PrintAttributes;
import android.print.PrintDocumentAdapter;
import android.print.PrintDocumentInfo;
import android.print.PrintManager;
import android.provider.OpenableColumns;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import android.widget.Toast;

import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.InputStream;
import java.io.OutputStream;
import java.util.ArrayList;
import java.util.List;
import java.util.zip.ZipEntry;
import java.util.zip.ZipInputStream;

/**
 * The app itself is the Rust library that NativeActivity loads; this class
 * only adds what needs Android's own screens: picking homebrew files,
 * choosing a character picture, and printing an exported character (or
 * saving it as a PDF).
 *
 * The Rust side asks by writing the file "import.request" into the app's
 * files folder. While the app is in front this activity looks for that file,
 * opens Android's file picker, and copies what the player picks into
 * files/homebrew/, where the Rust side finds it: .toml files as they are,
 * and the .toml files inside a .zip with their folders.
 *
 * A character picture works the same way: "portrait.request" holds where
 * the picture goes; the picked photo is turned upright, made small and saved
 * there as a PNG.
 *
 * Printing works the same way: the Rust side writes the exported page into
 * the files folder and its path into "print.request"; this activity opens
 * Android's print screen on that page. A character filled into the PDF
 * character sheet goes the same way: a ".pdf" is handed to the print screen
 * as it is.
 */
public class MainActivity extends NativeActivity {
    private static final int PICK_HOMEBREW = 4711;
    private static final int PICK_PORTRAIT = 4712;
    // the longest side of a kept character picture, in pixels (portrait.rs SIDE)
    private static final int PORTRAIT_SIDE = 768;
    // the kinds of picture a character picture can come from: the common photo
    // formats (HEIC is what many phone cameras save; Android reads it from 9 on)
    private static final String[] PORTRAIT_TYPES = {"image/jpeg", "image/png", "image/webp", "image/heic", "image/heif"};
    // where the picture being picked goes, until the picker answers
    private File portraitTarget;
    private final Handler handler = new Handler(Looper.getMainLooper());
    // the page being printed, kept until its print job has taken it
    private WebView printView;
    private final Runnable poll = new Runnable() {
        @Override
        public void run() {
            File request = new File(getFilesDir(), "import.request");
            if (request.exists() && request.delete()) {
                pick();
            }
            File portrait = new File(getFilesDir(), "portrait.request");
            if (portrait.exists()) {
                String to = readText(portrait).trim();
                if (portrait.delete() && !to.isEmpty()) {
                    pickPortrait(new File(to));
                }
            }
            File print = new File(getFilesDir(), "print.request");
            if (print.exists()) {
                String page = readText(print).trim();
                if (print.delete() && !page.isEmpty()) {
                    print(new File(page));
                }
            }
            handler.postDelayed(this, 400);
        }
    };

    @Override
    protected void onResume() {
        super.onResume();
        handler.removeCallbacks(poll);
        handler.post(poll);
    }

    @Override
    protected void onPause() {
        handler.removeCallbacks(poll);
        super.onPause();
    }

    /**
     * Open Android's print screen on an exported page (print it, or "Save as
     * PDF"). The page is loaded into a WebView that isn't shown; it is kept
     * here until the print job has taken it. Only pages in the app's own
     * files folder are printed.
     */
    private void print(File page) {
        try {
            String root = getFilesDir().getCanonicalPath() + File.separator;
            if (!page.getCanonicalPath().startsWith(root) || !page.exists()) {
                return;
            }
            if (page.getName().endsWith(".pdf")) {
                printPdf(page);
                return;
            }
            final String html = readText(page);
            String title = page.getName();
            if (title.endsWith(".html")) {
                title = title.substring(0, title.length() - 5);
            }
            final String job = title.replace('_', ' ');
            WebView view = new WebView(this);
            printView = view;
            view.setWebViewClient(new WebViewClient() {
                @Override
                public void onPageFinished(WebView v, String url) {
                    PrintManager pm = (PrintManager) getSystemService(PRINT_SERVICE);
                    if (pm != null) {
                        pm.print(job, v.createPrintDocumentAdapter(job), new PrintAttributes.Builder().build());
                    }
                }
            });
            view.loadDataWithBaseURL(null, html, "text/html", "UTF-8", null);
        } catch (Exception e) {
            Toast.makeText(this, "Couldn't open the print screen", Toast.LENGTH_LONG).show();
        }
    }

    /**
     * Open Android's print screen on a PDF the app wrote (the filled
     * character sheet): the file is handed over as it is, to print or to
     * "Save as PDF".
     */
    private void printPdf(final File pdf) {
        String title = pdf.getName();
        final String job = title.substring(0, title.length() - 4).replace('_', ' ');
        PrintManager pm = (PrintManager) getSystemService(PRINT_SERVICE);
        if (pm == null) {
            return;
        }
        PrintDocumentAdapter adapter = new PrintDocumentAdapter() {
            @Override
            public void onLayout(PrintAttributes was, PrintAttributes now, CancellationSignal cancel, LayoutResultCallback done, Bundle extras) {
                if (cancel.isCanceled()) {
                    done.onLayoutCancelled();
                    return;
                }
                PrintDocumentInfo info = new PrintDocumentInfo.Builder(job + ".pdf").setContentType(PrintDocumentInfo.CONTENT_TYPE_DOCUMENT).setPageCount(PrintDocumentInfo.PAGE_COUNT_UNKNOWN).build();
                done.onLayoutFinished(info, !now.equals(was));
            }

            @Override
            public void onWrite(PageRange[] pages, ParcelFileDescriptor to, CancellationSignal cancel, WriteResultCallback done) {
                try (InputStream in = new FileInputStream(pdf); OutputStream out = new FileOutputStream(to.getFileDescriptor())) {
                    byte[] buf = new byte[16384];
                    int n;
                    while ((n = in.read(buf)) > 0) {
                        out.write(buf, 0, n);
                    }
                    done.onWriteFinished(new PageRange[] {PageRange.ALL_PAGES});
                } catch (Exception e) {
                    done.onWriteFailed("Couldn't read the sheet");
                }
            }
        };
        // the sheet is a US Letter page
        pm.print(job, adapter, new PrintAttributes.Builder().setMediaSize(PrintAttributes.MediaSize.NA_LETTER).build());
    }

    private static String readText(File f) {
        try (InputStream in = new FileInputStream(f)) {
            ByteArrayOutputStream out = new ByteArrayOutputStream();
            byte[] buf = new byte[16384];
            int n;
            while ((n = in.read(buf)) > 0) {
                out.write(buf, 0, n);
            }
            return out.toString("UTF-8");
        } catch (Exception e) {
            return "";
        }
    }

    /** Open Android's picker on photos; the answer comes to onActivityResult. */
    private void pickPortrait(File to) {
        try {
            File dir = new File(getFilesDir(), "portraits");
            String root = dir.getCanonicalPath() + File.separator;
            // a picture only goes into the app's own portraits folder
            if (!to.getCanonicalPath().startsWith(root) || !to.getName().endsWith(".png")) {
                return;
            }
            dir.mkdirs();
            portraitTarget = to;
            Intent intent = new Intent(Intent.ACTION_OPEN_DOCUMENT);
            intent.addCategory(Intent.CATEGORY_OPENABLE);
            intent.setType("image/*");
            intent.putExtra(Intent.EXTRA_MIME_TYPES, PORTRAIT_TYPES);
            startActivityForResult(intent, PICK_PORTRAIT);
        } catch (Exception e) {
            portraitTarget = null;
            Toast.makeText(this, "No photo picker on this device", Toast.LENGTH_LONG).show();
        }
    }

    /**
     * Keep the picked photo as a character picture: turned the way the camera
     * held it, made small, written as a PNG beside the old one and then moved
     * over it, so the app never reads half a picture.
     */
    private void savePortrait(Uri uri, File to) {
        String type = getContentResolver().getType(uri);
        if (type == null || !java.util.Arrays.asList(PORTRAIT_TYPES).contains(type.toLowerCase(java.util.Locale.ROOT))) {
            Toast.makeText(this, "Pick a JPEG, PNG, WebP or HEIC picture", Toast.LENGTH_LONG).show();
            return;
        }
        try {
            // first only the size, to read a big photo at a fraction of it
            BitmapFactory.Options bounds = new BitmapFactory.Options();
            bounds.inJustDecodeBounds = true;
            try (InputStream in = getContentResolver().openInputStream(uri)) {
                BitmapFactory.decodeStream(in, null, bounds);
            }
            int longest = Math.max(bounds.outWidth, bounds.outHeight);
            if (longest <= 0) {
                throw new Exception("not a picture");
            }
            BitmapFactory.Options opts = new BitmapFactory.Options();
            opts.inSampleSize = 1;
            while (longest / (opts.inSampleSize * 2) >= PORTRAIT_SIDE) {
                opts.inSampleSize *= 2;
            }
            Bitmap bmp;
            try (InputStream in = getContentResolver().openInputStream(uri)) {
                bmp = BitmapFactory.decodeStream(in, null, opts);
            }
            if (bmp == null) {
                throw new Exception("not a picture");
            }
            int turn = 0;
            try (InputStream in = getContentResolver().openInputStream(uri)) {
                if (in != null) {
                    int o = new ExifInterface(in).getAttributeInt(ExifInterface.TAG_ORIENTATION, ExifInterface.ORIENTATION_NORMAL);
                    turn = o == ExifInterface.ORIENTATION_ROTATE_90 ? 90 : o == ExifInterface.ORIENTATION_ROTATE_180 ? 180 : o == ExifInterface.ORIENTATION_ROTATE_270 ? 270 : 0;
                }
            } catch (Exception ignored) {
            }
            float scale = Math.min(1f, (float) PORTRAIT_SIDE / Math.max(bmp.getWidth(), bmp.getHeight()));
            Matrix m = new Matrix();
            m.postScale(scale, scale);
            m.postRotate(turn);
            Bitmap kept = Bitmap.createBitmap(bmp, 0, 0, bmp.getWidth(), bmp.getHeight(), m, true);
            File tmp = new File(to.getPath() + ".tmp");
            try (OutputStream out = new FileOutputStream(tmp)) {
                kept.compress(Bitmap.CompressFormat.PNG, 100, out);
            }
            if (!tmp.renameTo(to)) {
                to.delete();
                if (!tmp.renameTo(to)) {
                    throw new Exception("cannot save");
                }
            }
            Toast.makeText(this, "Picture added", Toast.LENGTH_SHORT).show();
        } catch (Exception e) {
            Toast.makeText(this, "Couldn't use that picture", Toast.LENGTH_LONG).show();
        }
    }

    private void pick() {
        Intent intent = new Intent(Intent.ACTION_OPEN_DOCUMENT);
        intent.addCategory(Intent.CATEGORY_OPENABLE);
        intent.setType("*/*");
        intent.putExtra(Intent.EXTRA_ALLOW_MULTIPLE, true);
        try {
            startActivityForResult(intent, PICK_HOMEBREW);
        } catch (Exception e) {
            Toast.makeText(this, "No file picker on this device", Toast.LENGTH_LONG).show();
        }
    }

    @Override
    protected void onActivityResult(int requestCode, int resultCode, Intent data) {
        super.onActivityResult(requestCode, resultCode, data);
        if (requestCode == PICK_PORTRAIT) {
            File to = portraitTarget;
            portraitTarget = null;
            if (resultCode == RESULT_OK && data != null && data.getData() != null && to != null) {
                savePortrait(data.getData(), to);
            }
            return;
        }
        if (requestCode != PICK_HOMEBREW || resultCode != RESULT_OK || data == null) {
            return;
        }
        List<Uri> uris = new ArrayList<>();
        ClipData clip = data.getClipData();
        if (clip != null) {
            for (int i = 0; i < clip.getItemCount(); i++) {
                uris.add(clip.getItemAt(i).getUri());
            }
        } else if (data.getData() != null) {
            uris.add(data.getData());
        }
        File homebrew = new File(getFilesDir(), "homebrew");
        homebrew.mkdirs();
        int files = 0;
        int skipped = 0;
        for (Uri uri : uris) {
            String name = clean(displayName(uri));
            String lower = name.toLowerCase();
            try {
                if (lower.endsWith(".toml")) {
                    try (InputStream in = getContentResolver().openInputStream(uri)) {
                        copy(in, new File(homebrew, name));
                    }
                    files++;
                } else if (lower.endsWith(".zip")) {
                    try (InputStream in = getContentResolver().openInputStream(uri)) {
                        files += unzip(in, new File(homebrew, name.substring(0, name.length() - 4)));
                    }
                } else {
                    skipped++;
                }
            } catch (Exception e) {
                skipped++;
            }
        }
        String message = "Imported " + files + " homebrew file(s)";
        if (skipped > 0) {
            message += "; " + skipped + " skipped (only .toml and .zip)";
        }
        Toast.makeText(this, message, Toast.LENGTH_LONG).show();
    }

    private String displayName(Uri uri) {
        try (Cursor c = getContentResolver().query(uri, new String[] {OpenableColumns.DISPLAY_NAME}, null, null, null)) {
            if (c != null && c.moveToFirst()) {
                String n = c.getString(0);
                if (n != null && !n.isEmpty()) {
                    return n;
                }
            }
        } catch (Exception ignored) {
        }
        String last = uri.getLastPathSegment();
        return last == null ? "homebrew.toml" : last;
    }

    /** A plain file name: no folders, nothing hidden. */
    private static String clean(String name) {
        String n = name.replace('\\', '/');
        n = n.substring(n.lastIndexOf('/') + 1).replaceAll("[^A-Za-z0-9._ -]", "_");
        while (n.startsWith(".") || n.startsWith("_")) {
            n = n.substring(1);
        }
        return n.isEmpty() ? "homebrew.toml" : n;
    }

    private static void copy(InputStream in, File to) throws Exception {
        if (in == null) {
            throw new Exception("cannot open");
        }
        try (OutputStream out = new FileOutputStream(to)) {
            byte[] buf = new byte[16384];
            int n;
            while ((n = in.read(buf)) > 0) {
                out.write(buf, 0, n);
            }
        }
    }

    /** The .toml files of a zipped pack, each in its folder under `root`. */
    private static int unzip(InputStream in, File root) throws Exception {
        if (in == null) {
            throw new Exception("cannot open");
        }
        int files = 0;
        String rootPath = root.getCanonicalPath() + File.separator;
        try (ZipInputStream zip = new ZipInputStream(in)) {
            ZipEntry entry;
            while ((entry = zip.getNextEntry()) != null) {
                String name = entry.getName().replace('\\', '/');
                if (entry.isDirectory() || !name.toLowerCase().endsWith(".toml")) {
                    continue;
                }
                File to = new File(root, name);
                // an entry may not write outside the pack's own folder
                if (!to.getCanonicalPath().startsWith(rootPath)) {
                    continue;
                }
                File parent = to.getParentFile();
                if (parent != null) {
                    parent.mkdirs();
                }
                try (OutputStream out = new FileOutputStream(to)) {
                    byte[] buf = new byte[16384];
                    int n;
                    while ((n = zip.read(buf)) > 0) {
                        out.write(buf, 0, n);
                    }
                }
                files++;
            }
        }
        return files;
    }
}
