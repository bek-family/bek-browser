package io.github.bek_family.browser;

import android.app.ActivityManager;
import android.content.ActivityNotFoundException;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Intent;
import android.content.res.Configuration;
import android.graphics.Bitmap;
import android.graphics.Color;
import android.graphics.Insets;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.os.PerformanceHintManager;
import android.os.PersistableBundle;
import android.os.Process;
import android.util.Log;
import android.view.Display;
import android.view.Surface;
import android.view.View;
import android.view.Window;
import android.view.WindowInsets;
import android.view.WindowInsetsController;
import android.view.WindowManager;
import android.widget.Toast;
import android.window.SplashScreenView;

import androidx.annotation.RequiresApi;

import com.google.androidgamesdk.GameActivity;

/**
 * The browser's activity: GameActivity, which runs the native library
 * (libbek_browser.so, crates/android) and hands it the window, the touches
 * and the keyboard's text; and what the native side asks of Android that
 * only Java reaches. The native side calls these methods from its own
 * thread: each that touches the views or starts another activity is posted
 * to the activity's. The store's program (io.github.bek_family.store) has
 * the same activity; its native side begins on the store.
 */
public final class BrowserActivity extends GameActivity {
    /** What a home-screen icon of a Bek app asks for, and which app (its target). */
    static final String OPEN_APP = "io.github.bek_family.browser.OPEN_APP";
    static final String EXTRA_APP = "io.github.bek_family.browser.APP";

    /** How long a secret copied (a password) stays on the clipboard. */
    private static final long SECRET_KEPT_MS = 30_000;
    /** ClipDescription.EXTRA_IS_SENSITIVE, named in API 33. */
    private static final String SENSITIVE = "android.content.extra.IS_SENSITIVE";
    /** Dark icons on the system's bars: "light bars". */
    private static final int LIGHT_BARS =
        WindowInsetsController.APPEARANCE_LIGHT_STATUS_BARS
            | WindowInsetsController.APPEARANCE_LIGHT_NAVIGATION_BARS;

    /** How long the system's picture of the start is kept, at the most, and how long it fades. */
    private static final long START_KEPT_MS = 6_000;
    private static final long START_FADES_MS = 160;

    private final Handler main = new Handler(Looper.getMainLooper());
    /**
     * The system's picture of the start, over the window until the native
     * side has drawn a page under it: without it the window would be black,
     * and then say that it is opening.
     */
    private SplashScreenView start;
    private boolean opened;
    /** The apps' icons on the home screen. */
    private Shortcuts shortcuts;
    /**
     * What the activity was last started for, until the native side takes
     * it: an app's target, from its home-screen icon; "" for the browser
     * itself; null when nothing new.
     */
    private String launch;
    private ClipboardManager clipboard;
    /** What the system is told of the frames by; null where it takes no such hints. */
    private PerformanceHintManager.Session deadline;
    /**
     * The clipboard's changes since a secret was put on it: the first is
     * the secret's own. Counted, not read: an app behind another may not
     * read the clipboard, and a secret must leave it all the same.
     */
    private int changes;
    /** The song apps play, one at a time for all of them. */
    private final Sound sound = new Sound();
    /** The system's pickers open, and what became of those closed. */
    private final Pickers pickers = new Pickers(this);
    /** The web's pages, a WebView a tab. */
    private final WebPanes webs = new WebPanes(this);
    /** A text field's menu, at a long press. */
    private final FieldMenu fieldMenu = new FieldMenu(this);
    /** The bar's popup over a web page, every touch on it the browser's. */
    private final PopupLayer popupLayer =
        new PopupLayer(this, (view, touch) -> processMotionEvent(touch));

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        if (Build.VERSION.SDK_INT >= 31) {
            getSplashScreen().setOnExitAnimationListener(this::keepStart);
            main.postDelayed(this::opened, START_KEPT_MS);
        }
        clipboard = getSystemService(ClipboardManager.class);
        clipboard.addPrimaryClipChangedListener(() -> changes++);
        edgeToEdge(getWindow());
        shortcuts = new Shortcuts(this);
        launched(getIntent());
    }

    @RequiresApi(31)
    private void keepStart(SplashScreenView view) {
        start = view;
        if (opened) {
            fadeStart();
        }
    }

    @RequiresApi(31)
    private void fadeStart() {
        SplashScreenView gone = start;
        start = null;
        if (gone != null) {
            gone.animate().alpha(0).setDuration(START_FADES_MS).withEndAction(gone::remove);
        }
    }

    /** The first page is drawn: the system's picture of the start gives way to it. */
    public void opened() {
        main.post(() -> {
            opened = true;
            if (Build.VERSION.SDK_INT >= 31) {
                fadeStart();
            }
        });
    }

    @Override
    protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        setIntent(intent);
        launched(intent);
    }

    private synchronized void launched(Intent intent) {
        String app = intent == null ? null : intent.getStringExtra(EXTRA_APP);
        launch = app == null ? "" : app;
    }

    /** What the activity was started for since last asked (see `launch`). */
    public synchronized String takeLaunch() {
        String taken = launch;
        launch = null;
        return taken;
    }

    /**
     * The app `target` put on the home screen: its title, and its icon, the
     * picture in the file `picture`; or, when that is "" or no picture, its
     * letter on its colour.
     */
    public void pinApp(String target, String title, String picture, String letter, int color) {
        main.post(() -> {
            Bitmap own = picture.isEmpty() ? null : Shortcuts.ofPicture(this, picture);
            Bitmap icon = own == null ? Shortcuts.ofLetter(this, letter, color) : own;
            shortcuts.pin(target, title, icon);
        });
    }

    /** The site at `address` opened in the phone's own browser; nothing but a site is. */
    public void browse(String address) {
        Uri site = Uri.parse(address);
        if (!"https".equals(site.getScheme()) && !"http".equals(site.getScheme())) {
            return;
        }
        main.post(() -> {
            try {
                startActivity(new Intent(Intent.ACTION_VIEW, site));
            } catch (ActivityNotFoundException missing) {
                Toast.makeText(this, R.string.cannot_browse, Toast.LENGTH_SHORT).show();
            }
        });
    }

    /** What the phone's recent apps call the browser now: an app's title; its own for "". */
    public void taskLabel(String label) {
        main.post(() -> setTaskDescription(
            new ActivityManager.TaskDescription(label.isEmpty() ? null : label)));
    }

    @Override
    protected void onResume() {
        super.onResume();
        shortcuts.cameBack();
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

    /**
     * The display asked to show the window at its highest rate, while
     * something on it moves; or left to choose its own again.
     */
    public void hurry(boolean on) {
        if (Build.VERSION.SDK_INT < 30) {
            return;
        }
        main.post(() -> {
            Surface surface = mSurfaceView.getHolder().getSurface();
            if (surface.isValid()) {
                surface.setFrameRate(on ? highestRate() : 0,
                    Surface.FRAME_RATE_COMPATIBILITY_DEFAULT);
            }
        });
    }

    /** The highest rate the display has at the size it shows now. */
    private float highestRate() {
        Display display = getWindowManager().getDefaultDisplay();
        Display.Mode shown = display.getMode();
        float highest = shown.getRefreshRate();
        for (Display.Mode mode : display.getSupportedModes()) {
            if (mode.getPhysicalWidth() == shown.getPhysicalWidth()) {
                highest = Math.max(highest, mode.getRefreshRate());
            }
        }
        return highest;
    }

    /**
     * The thread this is called on, which draws the frames, given a
     * display's priority, and the system told how soon each must be done,
     * for it to run the thread as fast as that takes (Android 12 and
     * later).
     */
    public void drawFirst() {
        Process.setThreadPriority(Process.THREAD_PRIORITY_DISPLAY);
        PerformanceHintManager hints = Build.VERSION.SDK_INT < 31
            ? null : getSystemService(PerformanceHintManager.class);
        if (hints != null) {
            long frame = (long) (1e9 / highestRate());
            deadline = hints.createHintSession(new int[] {Process.myTid()}, frame);
        }
    }

    /** How long the last frame took, in ns; on the thread that draws them. */
    public void drew(long ns) {
        if (deadline != null && Build.VERSION.SDK_INT >= 31) {
            deadline.reportActualWorkDuration(ns);
        }
    }

    /** Whether a developer asked for the log's `tag`: `setprop log.tag.TAG DEBUG`. */
    public boolean logs(String tag) {
        return Log.isLoggable(tag, Log.DEBUG);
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
     * minute, unless something else was copied since as far as the system
     * tells: it does not tell an app behind another, so a secret then goes
     * off whatever was copied since.
     */
    public void copy(String text, boolean secret) {
        main.post(() -> {
            ClipData clip = ClipData.newPlainText("", text);
            if (secret) {
                PersistableBundle extras = new PersistableBundle();
                extras.putBoolean(SENSITIVE, true);
                clip.getDescription().setExtras(extras);
            }
            changes = 0;
            clipboard.setPrimaryClip(clip);
            if (secret) {
                main.postDelayed(this::forget, SECRET_KEPT_MS);
            }
        });
    }

    /** The secret taken off the clipboard, if it is still the last thing put on it. */
    private void forget() {
        if (changes <= 1) {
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

    /**
     * The navigation bar in the colour the page ends in, as some phones
     * (MIUI's three buttons) paint it themselves however clear it is asked
     * to be.
     */
    public void foot(int color) {
        main.post(() -> getWindow().setNavigationBarColor(color));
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

    /** A page made for tab `tab`, loading `uri`. */
    public void webOpen(long tab, String uri) {
        main.post(() -> webs.open(tab, uri));
    }

    public void webLoad(long tab, String uri) {
        main.post(() -> webs.load(tab, uri));
    }

    /** Tab `tab`'s page sent back, forward, loaded again or stopped (WebPanes' ways). */
    public void webGo(long tab, int way) {
        main.post(() -> webs.go(tab, way));
    }

    public void webZoom(long tab, int percent) {
        main.post(() -> webs.zoom(tab, percent));
    }

    public void webClose(long tab) {
        main.post(() -> webs.close(tab));
    }

    /** The pages placed where the page is, in the screen's pixels. */
    public void webPlace(int x, int y, int width, int height) {
        main.post(() -> webs.place(x, y, width, height));
    }

    /** Tab `tab`'s page shown, the others hidden; none for -1. */
    public void webShow(long tab) {
        main.post(() -> webs.show(tab));
    }

    /** What tab `tab`'s page said of itself since last asked (WebPanes' news). */
    public String[] webNews(long tab) {
        return webs.news(tab);
    }

    /** The bar's popup shown over a web page: its place, size and premultiplied RGBA. */
    public void popupShow(int x, int y, int width, int height, byte[] rgba) {
        main.post(() -> popupLayer.show(x, y, width, height, rgba));
    }

    public void popupHide() {
        main.post(popupLayer::hide);
    }

    /** A text field's menu shown at (`x`, `y`): its items, and those that may be chosen. */
    public void fieldMenu(int x, int y, String[] labels, boolean[] enabled) {
        fieldMenu.opening();
        main.post(() -> fieldMenu.show(x, y, labels, enabled));
    }

    /** What became of the field's menu (FieldMenu's NONE, OPEN, DISMISSED, or the item chosen). */
    public int menuChosen() {
        return fieldMenu.chosen();
    }

    /** The keyboard's focus taken back from a web page, for the browser's own fields. */
    public void takeFocus() {
        main.post(() -> mSurfaceView.requestFocus());
    }

    /**
     * The browser sent behind the other apps, alive, as Back on an app's
     * first page does since Android 12: opened again, it is as it was.
     */
    public void toBack() {
        main.post(() -> moveTaskToBack(true));
    }
}
