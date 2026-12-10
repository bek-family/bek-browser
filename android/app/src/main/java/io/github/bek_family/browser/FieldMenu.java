package io.github.bek_family.browser;

import android.app.Activity;
import android.view.View;
import android.widget.FrameLayout;
import android.widget.PopupMenu;

/**
 * A text field's menu, at a long press: Cut, Copy, Paste and Select all,
 * each offered where it may be done; the system's own PopupMenu, below
 * the place pressed. What is chosen waits until the native side takes it.
 */
final class FieldMenu {
    /** What `chosen` says: no menu, one open, or one closed with nothing chosen. */
    static final int NONE = -3;
    static final int OPEN = -2;
    static final int DISMISSED = -1;

    private final Activity activity;
    private int choice = NONE;

    FieldMenu(Activity activity) {
        this.activity = activity;
    }

    /** The menu shown at (`x`, `y`) on the screen, on the main thread. */
    void show(int x, int y, String[] labels, boolean[] enabled) {
        View anchor = new View(activity);
        FrameLayout.LayoutParams place = new FrameLayout.LayoutParams(1, 1);
        place.leftMargin = x;
        place.topMargin = y;
        activity.addContentView(anchor, place);
        PopupMenu menu = new PopupMenu(activity, anchor);
        for (int item = 0; item < labels.length; item++) {
            menu.getMenu().add(0, item, item, labels[item]).setEnabled(enabled[item]);
        }
        menu.setOnMenuItemClickListener(item -> {
            choose(item.getItemId());
            return true;
        });
        menu.setOnDismissListener(closed -> {
            choose(DISMISSED);
            ((FrameLayout) anchor.getParent()).removeView(anchor);
        });
        menu.show();
    }

    /** A menu about to be shown: open from now on, for the native side asking. */
    synchronized void opening() {
        choice = OPEN;
    }

    /** An item chosen, or the menu closed: only the first of them counts. */
    private synchronized void choose(int chosen) {
        if (choice == OPEN) {
            choice = chosen;
        }
    }

    /** What became of the menu: NONE, OPEN, DISMISSED or the item chosen; told once. */
    synchronized int chosen() {
        int chosen = choice;
        if (chosen != OPEN) {
            choice = NONE;
        }
        return chosen;
    }
}
