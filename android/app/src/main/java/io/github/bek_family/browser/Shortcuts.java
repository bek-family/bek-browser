package io.github.bek_family.browser;

import android.app.Activity;
import android.app.AlertDialog;
import android.app.AppOpsManager;
import android.app.PendingIntent;
import android.content.ActivityNotFoundException;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.content.pm.ShortcutInfo;
import android.content.pm.ShortcutManager;
import android.content.res.Configuration;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.graphics.Canvas;
import android.graphics.Color;
import android.graphics.LinearGradient;
import android.graphics.Paint;
import android.graphics.RectF;
import android.graphics.Shader;
import android.graphics.Typeface;
import android.graphics.drawable.Icon;
import android.net.Uri;
import android.os.Process;
import android.provider.Settings;
import android.widget.Toast;

import androidx.core.content.ContextCompat;

import java.lang.reflect.Method;

/**
 * A Bek app put on the phone's home screen: a pinned shortcut, its icon
 * the app's own, else its letter on its colour as the start page draws its
 * tile, that opens the program on the app alone
 * (`BrowserActivity.OPEN_APP`).
 */
final class Shortcuts {
    /** An adaptive icon's side, and the part of it in its middle that a mask shows, in dp. */
    private static final float SIDE_DP = 108f;
    private static final float SHOWN_DP = 72f;
    private static final float LETTER_SHARE = 0.36f;

    /** Xiaomi's permission to put icons on the home screen, which Android has not: its number. */
    private static final int MIUI_SHORTCUTS = 10017;
    /** Xiaomi's page of a program's permissions, and what names the program to it. */
    private static final String MIUI_EDITOR = "miui.intent.action.APP_PERM_EDITOR";
    private static final String MIUI_EDITED = "extra_pkgname";
    /** What the launcher says once the icon is there. */
    private static final String PINNED = "io.github.bek_family.browser.PINNED";

    private final Activity activity;
    /** The icon to put there once the person lets it: they were sent to allow it. */
    private Runnable waiting;

    /** For `activity`, once it is made. */
    Shortcuts(Activity activity) {
        this.activity = activity;
        BroadcastReceiver done = new BroadcastReceiver() {
            @Override
            public void onReceive(Context context, Intent intent) {
                say(R.string.pinned);
            }
        };
        ContextCompat.registerReceiver(activity, done, new IntentFilter(PINNED),
            ContextCompat.RECEIVER_NOT_EXPORTED);
    }

    /**
     * `target`'s icon put on the home screen, on the main thread: asked of
     * the system; or, where the phone does not let the program, said so,
     * with the way to allow it, and put there once it is allowed.
     */
    void pin(String target, String title, Bitmap icon) {
        ShortcutManager shortcuts = activity.getSystemService(ShortcutManager.class);
        if (shortcuts == null || !shortcuts.isRequestPinShortcutSupported()) {
            say(R.string.cannot_pin);
        } else if (isForbidden()) {
            waiting = () -> pin(target, title, icon);
            askToAllow();
        } else {
            request(shortcuts, target, title, icon);
        }
    }

    /** The activity in front again: an icon that waited to be allowed put there, if it is now. */
    void cameBack() {
        Runnable icon = waiting;
        if (icon != null && !isForbidden()) {
            waiting = null;
            icon.run();
        }
    }

    /**
     * Whether the phone refuses the program's icons without a word, as
     * Xiaomi's do until the person allows them. Android has no way to ask;
     * Xiaomi's is reached by its number.
     */
    private boolean isForbidden() {
        try {
            AppOpsManager permissions = activity.getSystemService(AppOpsManager.class);
            Method check = AppOpsManager.class.getMethod(
                "checkOpNoThrow", int.class, int.class, String.class);
            Object mode = check.invoke(
                permissions, MIUI_SHORTCUTS, Process.myUid(), activity.getPackageName());
            return mode instanceof Integer
                && ((int) mode == AppOpsManager.MODE_IGNORED || (int) mode == AppOpsManager.MODE_ERRORED);
        } catch (ReflectiveOperationException | RuntimeException notXiaomis) {
            return false;
        }
    }

    private void askToAllow() {
        new AlertDialog.Builder(activity, phonesOwnDialog())
            .setTitle(R.string.allow_pin)
            .setMessage(R.string.allow_pin_how)
            .setNegativeButton(android.R.string.cancel, (dialog, which) -> waiting = null)
            .setPositiveButton(R.string.open_settings, (dialog, which) -> openPermissions())
            .setOnCancelListener(dialog -> waiting = null)
            .show();
    }

    /** The look of the phone's own questions, light or dark as the phone is. */
    private int phonesOwnDialog() {
        int night = activity.getResources().getConfiguration().uiMode & Configuration.UI_MODE_NIGHT_MASK;
        return night == Configuration.UI_MODE_NIGHT_YES
            ? android.R.style.Theme_DeviceDefault_Dialog_Alert
            : android.R.style.Theme_DeviceDefault_Light_Dialog_Alert;
    }

    private void openPermissions() {
        Intent xiaomis = new Intent(MIUI_EDITOR).putExtra(MIUI_EDITED, activity.getPackageName());
        Intent androids = new Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS,
            Uri.fromParts("package", activity.getPackageName(), null));
        for (Intent page : new Intent[] {xiaomis, androids}) {
            try {
                activity.startActivity(page);
                return;
            } catch (ActivityNotFoundException | SecurityException missing) {
                // The next one, then.
            }
        }
    }

    private void say(int words) {
        Toast.makeText(activity, words, Toast.LENGTH_SHORT).show();
    }

    private void request(ShortcutManager shortcuts, String target, String title, Bitmap icon) {
        Intent open = new Intent(activity, BrowserActivity.class)
            .setAction(BrowserActivity.OPEN_APP)
            .putExtra(BrowserActivity.EXTRA_APP, target);
        ShortcutInfo info = new ShortcutInfo.Builder(activity, "app:" + target)
            .setShortLabel(title)
            .setLongLabel(title)
            .setIcon(Icon.createWithAdaptiveBitmap(icon))
            .setIntent(open)
            .build();
        PendingIntent done = PendingIntent.getBroadcast(activity, 0,
            new Intent(PINNED).setPackage(activity.getPackageName()), PendingIntent.FLAG_IMMUTABLE);
        shortcuts.requestPinShortcut(info, done.getIntentSender());
    }

    /**
     * The icon of an app whose own is the picture in `file`: the picture as
     * large as what a mask shows, and around it and behind its round corners
     * the colours of its top and its foot. Null when it is no picture.
     */
    static Bitmap ofPicture(Activity activity, String file) {
        Bitmap picture = BitmapFactory.decodeFile(file);
        if (picture == null) {
            return null;
        }
        Bitmap icon = empty(activity);
        Canvas canvas = new Canvas(icon);
        float side = icon.getWidth();
        float edge = (side - side * SHOWN_DP / SIDE_DP) / 2f;
        // A little inside the picture: its very edge is half transparent.
        int middle = picture.getWidth() / 2;
        int inside = picture.getHeight() / 32;
        int top = 0xFF000000 | picture.getPixel(middle, inside);
        int foot = 0xFF000000 | picture.getPixel(middle, picture.getHeight() - 1 - inside);
        Paint ground = new Paint();
        ground.setShader(new LinearGradient(
            0, edge, 0, side - edge, top, foot, Shader.TileMode.CLAMP));
        canvas.drawPaint(ground);
        canvas.drawBitmap(picture, null, new RectF(edge, edge, side - edge, side - edge),
            new Paint(Paint.ANTI_ALIAS_FLAG | Paint.FILTER_BITMAP_FLAG));
        return icon;
    }

    private static Bitmap empty(Activity activity) {
        int side = Math.round(SIDE_DP * activity.getResources().getDisplayMetrics().density);
        return Bitmap.createBitmap(side, side, Bitmap.Config.ARGB_8888);
    }

    /** The icon of an app with none of its own: `color` all over, `letter` in its middle, white. */
    static Bitmap ofLetter(Activity activity, String letter, int color) {
        Bitmap icon = empty(activity);
        int side = icon.getWidth();
        Canvas canvas = new Canvas(icon);
        canvas.drawColor(color);
        Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
        paint.setColor(Color.WHITE);
        paint.setTextAlign(Paint.Align.CENTER);
        paint.setTypeface(Typeface.create(Typeface.DEFAULT, Typeface.BOLD));
        paint.setTextSize(side * LETTER_SHARE);
        Paint.FontMetrics metrics = paint.getFontMetrics();
        float baseline = side / 2f - (metrics.ascent + metrics.descent) / 2f;
        canvas.drawText(letter, side / 2f, baseline, paint);
        return icon;
    }
}
