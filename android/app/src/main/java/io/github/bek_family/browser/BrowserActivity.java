package io.github.bek_family.browser;

import android.content.ActivityNotFoundException;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Intent;
import android.content.res.Configuration;
import android.graphics.Color;
import android.graphics.Insets;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.os.PersistableBundle;
import android.view.View;
import android.view.Window;
import android.view.WindowInsets;
import android.view.WindowInsetsController;
import android.view.WindowManager;

import com.google.androidgamesdk.GameActivity;

/**
 * The browser's activity: GameActivity, which runs the native library
 * (libbek_browser.so, crates/android) and hands it the window, the touches
 * and the keyboard's text; and what the native side asks of Android that
 * only Java reaches. The native side calls these methods from its own
 * thread: each that touches the views or starts another activity is posted
 * to the activity's.
 */
public final class BrowserActivity extends GameActivity {
    /** How long a secret copied (a password) stays on the clipboard. */
    private static final long SECRET_KEPT_MS = 30_000;
    /** ClipDescription.EXTRA_IS_SENSITIVE, named in API 33. */
    private static final String SENSITIVE = "android.content.extra.IS_SENSITIVE";
    /** Dark icons on the system's bars: "light bars". */
    private static final int LIGHT_BARS =
        WindowInsetsController.APPEARANCE_LIGHT_STATUS_BARS
            | WindowInsetsController.APPEARANCE_LIGHT_NAVIGATION_BARS;

    private final Handler main = new Handler(Looper.getMainLooper());
    private ClipboardManager clipboard;
    /** The song apps play, one at a time for all of them. */
    private final Sound sound = new Sound();
    /** The system's pickers open, and what became of those closed. */
    private final Pickers pickers = new Pickers(this);

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        clipboard = getSystemService(ClipboardManager.class);
        edgeToEdge(getWindow());
    }

    @Override
    protected void onDestroy() {
        sound.stop();
        super.onDestroy();
    }

    @Override
    protected void onActivityResult(int request, int result, Intent data) {
        super.onActivityResult(request, result, data);
        pickers.closed(request, result, data);
    }

    /**
     * The window drawn under the system's bars on every version, as
     * Android 15 draws it anyway: the native side reads the insets and
     * keeps the bar and the page clear of them.
     */
    private static void edgeToEdge(Window window) {
        window.setStatusBarColor(Color.TRANSPARENT);
        window.setNavigationBarColor(Color.TRANSPARENT);
        if (Build.VERSION.SDK_INT >= 29) {
            window.setNavigationBarContrastEnforced(false);
        }
        WindowManager.LayoutParams params = window.getAttributes();
        params.layoutInDisplayCutoutMode =
            WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_SHORT_EDGES;
        window.setAttributes(params);
        if (Build.VERSION.SDK_INT >= 30) {
            window.setDecorFitsSystemWindows(false);
        } else {
            window.getDecorView().setSystemUiVisibility(
                View.SYSTEM_UI_FLAG_LAYOUT_STABLE
                    | View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION
                    | View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN);
        }
    }

    /** The system's language and region, as BCP 47: "uz-UZ". */
    public String locale() {
        return getResources().getConfiguration().getLocales().get(0).toLanguageTag();
    }

    /** Whether the system is in its dark theme. */
    public boolean night() {
        int mode = getResources().getConfiguration().uiMode;
        return (mode & Configuration.UI_MODE_NIGHT_MASK) == Configuration.UI_MODE_NIGHT_YES;
    }

    /** How many of the screen's pixels a density-independent pixel is. */
    public float density() {
        return getResources().getDisplayMetrics().density;
    }

    /**
     * What the system covers, in the screen's pixels: left, top, right and
     * bottom for its bars and the camera's cutout, then the keyboard's
     * height while it is up. Null before the window is attached.
     */
    public int[] insets() {
        WindowInsets insets = getWindow().getDecorView().getRootWindowInsets();
        if (insets == null) {
            return null;
        }
        if (Build.VERSION.SDK_INT >= 30) {
            Insets bars = insets.getInsets(
                WindowInsets.Type.systemBars() | WindowInsets.Type.displayCutout());
            Insets keys = insets.getInsets(WindowInsets.Type.ime());
            return new int[] {bars.left, bars.top, bars.right, bars.bottom, keys.bottom};
        }
        return new int[] {
            insets.getSystemWindowInsetLeft(), insets.getSystemWindowInsetTop(),
            insets.getSystemWindowInsetRight(), insets.getStableInsetBottom(),
            Math.max(0, insets.getSystemWindowInsetBottom() - insets.getStableInsetBottom()),
        };
    }

    /**
     * Text put on the clipboard. A secret is marked sensitive (the system
     * then hides it in its preview) and taken off again after half a
     * minute, unless something else was copied since.
     */
    public void copy(String text, boolean secret) {
        main.post(() -> {
            ClipData clip = ClipData.newPlainText("", text);
            if (secret) {
                PersistableBundle extras = new PersistableBundle();
                extras.putBoolean(SENSITIVE, true);
                clip.getDescription().setExtras(extras);
                main.postDelayed(() -> forget(text), SECRET_KEPT_MS);
            }
            clipboard.setPrimaryClip(clip);
        });
    }

    private void forget(String secret) {
        CharSequence kept = clipText();
        if (kept != null && secret.contentEquals(kept)) {
            clipboard.clearPrimaryClip();
        }
    }

    /** The clipboard's text; null for none. */
    public String paste() {
        CharSequence text = clipText();
        return text == null ? null : text.toString();
    }

    private CharSequence clipText() {
        ClipData clip = clipboard.getPrimaryClip();
        if (clip == null || clip.getItemCount() == 0) {
            return null;
        }
        return clip.getItemAt(0).coerceToText(this);
    }

    /** An address opened by the app the system opens it with: a web browser. */
    public void view(String uri) {
        main.post(() -> {
            try {
                startActivity(new Intent(Intent.ACTION_VIEW, Uri.parse(uri)));
            } catch (ActivityNotFoundException nothing) {
                // No app opens it: the address stays in the bar.
            }
        });
    }

    /** Dark icons on the system's bars over a light page, light ones over a dark. */
    public void barIcons(boolean dark) {
        main.post(() -> {
            Window window = getWindow();
            if (Build.VERSION.SDK_INT >= 30) {
                WindowInsetsController bars = window.getInsetsController();
                if (bars != null) {
                    bars.setSystemBarsAppearance(dark ? LIGHT_BARS : 0, LIGHT_BARS);
                }
                return;
            }
            View decor = window.getDecorView();
            int light = View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR
                | View.SYSTEM_UI_FLAG_LIGHT_NAVIGATION_BAR;
            int flags = decor.getSystemUiVisibility();
            decor.setSystemUiVisibility(dark ? flags | light : flags & ~light);
        });
    }

    /** The song in `file` played from its start, in the place of what played. */
    public void play(String file) {
        sound.play(file);
    }

    /** What plays: 0 stopped, 1 paused, 2 resumed, 3 sent `ms` into it. */
    public void steer(int how, int ms) {
        sound.steer(how, ms);
    }

    /** What plays now: whether it does (0, 1 paused, 2 playing), where, how long. */
    public int[] heard() {
        return sound.heard();
    }

    /**
     * The system's picker for picker `id`: files of `types` (MIME types or
     * endings) to open, one or `many`; or, with `save`, a place to save the
     * file at `save`, `name` suggested. What became of it is `picked(id)`'s.
     */
    public void pick(int id, String[] types, boolean many, String save, String name) {
        main.post(() -> pickers.open(id, types, many, save, name));
    }

    /**
     * What became of picker `id`, once it closed; null while it is open.
     * {"opened", file, name, …} for files picked (copied into the cache),
     * {"saved", name}, {"cancelled"} or {"failed", why}.
     */
    public String[] picked(int id) {
        return pickers.take(id);
    }

    /**
     * The browser sent behind the other apps, alive, as Back on an app's
     * first page does since Android 12: opened again, it is as it was.
     */
    public void toBack() {
        main.post(() -> moveTaskToBack(true));
    }
}
