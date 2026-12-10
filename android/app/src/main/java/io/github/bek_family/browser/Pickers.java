package io.github.bek_family.browser;

import android.app.Activity;
import android.content.ActivityNotFoundException;
import android.content.ClipData;
import android.content.Intent;
import android.database.Cursor;
import android.net.Uri;
import android.provider.OpenableColumns;
import android.webkit.MimeTypeMap;

import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;

/**
 * The system's own pickers, for the apps' `pick`: files to open, copied
 * into the browser's cache for the native side to read or copy on; or a
 * place to save a file the native side wrote. Each is known by the app's
 * number for it, and what became of it waits until the native side takes
 * it. Files are copied on a thread of their own: a large one takes time.
 */
final class Pickers {
    /** The request codes the activity is handed back, apart from others. */
    private static final int FIRST_REQUEST = 0x4b00;
    /** The most a file picked may hold: an app's limit (MAX_PICKED). */
    private static final long MOST_BYTES = 64L << 20;
    private static final int CHUNK = 64 << 10;

    /** A picker open: the app's number for it, and the file to save, if it saves. */
    private static final class Asked {
        final int id;
        final String save;

        Asked(int id, String save) {
            this.id = id;
            this.save = save;
        }
    }

    private final Activity activity;
    private final Map<Integer, Asked> open = new HashMap<>();
    private final Map<Integer, String[]> closed = new HashMap<>();
    private int next = FIRST_REQUEST;

    Pickers(Activity activity) {
        this.activity = activity;
    }

    /** The picker shown, on the main thread. */
    void open(int id, String[] types, boolean many, String save, String name) {
        Intent intent;
        if (save != null) {
            intent = new Intent(Intent.ACTION_CREATE_DOCUMENT)
                .addCategory(Intent.CATEGORY_OPENABLE)
                .setType(mimeOf(name))
                .putExtra(Intent.EXTRA_TITLE, name);
        } else {
            intent = new Intent(Intent.ACTION_OPEN_DOCUMENT)
                .addCategory(Intent.CATEGORY_OPENABLE)
                .setType("*/*")
                .putExtra(Intent.EXTRA_ALLOW_MULTIPLE, many);
            String[] mimes = mimes(types);
            if (mimes.length > 0) {
                intent.putExtra(Intent.EXTRA_MIME_TYPES, mimes);
            }
        }
        int request = next++;
        synchronized (this) {
            open.put(request, new Asked(id, save));
        }
        try {
            activity.startActivityForResult(intent, request);
        } catch (ActivityNotFoundException none) {
            finish(request, new String[] {"failed", "this phone has no file picker"});
        }
    }

    /** A picker closed, on the main thread: what was picked copied, or saved. */
    void closed(int request, int result, Intent data) {
        Asked asked;
        synchronized (this) {
            asked = open.get(request);
        }
        if (asked == null) {
            return;
        }
        if (result != Activity.RESULT_OK || data == null) {
            finish(request, new String[] {"cancelled"});
            return;
        }
        new Thread(() -> finish(request, asked.save != null
            ? save(asked.save, data.getData())
            : copy(asked.id, picked(data)))).start();
    }

    /** What became of the app's picker `id`; null while it is open. */
    synchronized String[] take(int id) {
        return closed.remove(id);
    }

    private synchronized void finish(int request, String[] what) {
        Asked asked = open.remove(request);
        if (asked != null) {
            closed.put(asked.id, what);
        }
    }

    private static List<Uri> picked(Intent data) {
        List<Uri> uris = new ArrayList<>();
        ClipData many = data.getClipData();
        if (many != null) {
            for (int item = 0; item < many.getItemCount(); item++) {
                uris.add(many.getItemAt(item).getUri());
            }
        } else if (data.getData() != null) {
            uris.add(data.getData());
        }
        return uris;
    }

    /** The files at `uris` copied into the cache: {"opened", file, name, …}. */
    private String[] copy(int id, List<Uri> uris) {
        File folder = new File(activity.getCacheDir(), "picked/" + id);
        File[] old = folder.listFiles();
        if (old != null) {
            for (File file : old) {
                file.delete();
            }
        }
        folder.mkdirs();
        List<String> opened = new ArrayList<>();
        opened.add("opened");
        for (int place = 0; place < uris.size(); place++) {
            Uri uri = uris.get(place);
            File file = new File(folder, Integer.toString(place));
            try (InputStream from = activity.getContentResolver().openInputStream(uri);
                 OutputStream to = new FileOutputStream(file)) {
                pour(from, to);
            } catch (IOException | RuntimeException failed) {
                return new String[] {"failed", nameOf(uri) + ": " + failed.getMessage()};
            }
            opened.add(file.getPath());
            opened.add(nameOf(uri));
        }
        return opened.toArray(new String[0]);
    }

    /** The file at `from` written where the person chose: {"saved", name}. */
    private String[] save(String from, Uri uri) {
        try (InputStream source = new FileInputStream(from);
             OutputStream to = activity.getContentResolver().openOutputStream(uri, "wt")) {
            pour(source, to);
        } catch (IOException | RuntimeException failed) {
            return new String[] {"failed", failed.getMessage()};
        } finally {
            new File(from).delete();
        }
        return new String[] {"saved", nameOf(uri)};
    }

    private static void pour(InputStream from, OutputStream to) throws IOException {
        if (from == null || to == null) {
            throw new IOException("it could not be opened");
        }
        byte[] chunk = new byte[CHUNK];
        long poured = 0;
        for (int read; (read = from.read(chunk)) > 0; ) {
            poured += read;
            if (poured > MOST_BYTES) {
                throw new IOException("it is larger than an app may take");
            }
            to.write(chunk, 0, read);
        }
    }

    /** The name the person knows the file at `uri` by. */
    private String nameOf(Uri uri) {
        String[] column = {OpenableColumns.DISPLAY_NAME};
        try (Cursor found = activity.getContentResolver().query(uri, column, null, null, null)) {
            if (found != null && found.moveToFirst() && !found.isNull(0)) {
                return found.getString(0);
            }
        } catch (RuntimeException unknown) {
            // Named by its address below.
        }
        String last = uri.getLastPathSegment();
        return last == null ? "file" : last;
    }

    /** The MIME types `types` name; none (every file) when one is an unknown ending. */
    private static String[] mimes(String[] types) {
        List<String> mimes = new ArrayList<>();
        for (String type : types) {
            String mime = type.contains("/") ? type : byEnding(type);
            if (mime == null) {
                return new String[0];
            }
            mimes.add(mime);
        }
        return mimes.toArray(new String[0]);
    }

    private static String byEnding(String type) {
        String ending = type.startsWith(".") ? type.substring(1) : type;
        return MimeTypeMap.getSingleton().getMimeTypeFromExtension(ending.toLowerCase(Locale.ROOT));
    }

    private static String mimeOf(String name) {
        int dot = name.lastIndexOf('.');
        String mime = dot < 0 ? null : byEnding(name.substring(dot));
        return mime == null ? "application/octet-stream" : mime;
    }
}
