package dev.dnddm.player;

import android.app.NativeActivity;
import android.content.ClipData;
import android.content.Intent;
import android.database.Cursor;
import android.net.Uri;
import android.os.Handler;
import android.os.Looper;
import android.provider.OpenableColumns;
import android.widget.Toast;

import java.io.File;
import java.io.FileOutputStream;
import java.io.InputStream;
import java.io.OutputStream;
import java.util.ArrayList;
import java.util.List;
import java.util.zip.ZipEntry;
import java.util.zip.ZipInputStream;

/**
 * The app itself is the Rust library that NativeActivity loads; this class
 * only adds what needs Android's own screens: picking homebrew files.
 *
 * The Rust side asks by writing the file "import.request" into the app's
 * files folder. While the app is in front this activity looks for that file,
 * opens Android's file picker, and copies what the player picks into
 * files/homebrew/, where the Rust side finds it: .toml files as they are,
 * and the .toml files inside a .zip with their folders.
 */
public class MainActivity extends NativeActivity {
    private static final int PICK_HOMEBREW = 4711;
    private final Handler handler = new Handler(Looper.getMainLooper());
    private final Runnable poll = new Runnable() {
        @Override
        public void run() {
            File request = new File(getFilesDir(), "import.request");
            if (request.exists() && request.delete()) {
                pick();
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
