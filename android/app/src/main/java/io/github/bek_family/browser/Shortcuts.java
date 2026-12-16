package io.github.bek_family.browser;

import android.app.Activity;
import android.content.Intent;
import android.content.pm.ShortcutInfo;
import android.content.pm.ShortcutManager;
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
import android.widget.Toast;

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

    private Shortcuts() {
    }

    /** The system asked to put `target`'s icon on the home screen; on the main thread. */
    static void pin(Activity activity, String target, String title, Bitmap icon) {
        ShortcutManager shortcuts = activity.getSystemService(ShortcutManager.class);
        if (shortcuts == null || !shortcuts.isRequestPinShortcutSupported()) {
            Toast.makeText(activity, R.string.cannot_pin, Toast.LENGTH_SHORT).show();
            return;
        }
        Intent open = new Intent(activity, BrowserActivity.class)
            .setAction(BrowserActivity.OPEN_APP)
            .putExtra(BrowserActivity.EXTRA_APP, target);
        ShortcutInfo info = new ShortcutInfo.Builder(activity, "app:" + target)
            .setShortLabel(title)
            .setLongLabel(title)
            .setIcon(Icon.createWithAdaptiveBitmap(icon))
            .setIntent(open)
            .build();
        shortcuts.requestPinShortcut(info, null);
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
