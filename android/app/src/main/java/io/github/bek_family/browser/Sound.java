package io.github.bek_family.browser;

import android.media.AudioAttributes;
import android.media.MediaPlayer;

import java.io.IOException;

/**
 * The song the apps play, one at a time for all of them, as a phone's
 * speaker plays it: the system's MediaPlayer on a file of the browser's
 * shared files. The native side steers it and asks what plays from its own
 * thread; the player's own news (a song's end) comes on the main thread.
 */
final class Sound {
    private static final int STOP = 0;
    private static final int PAUSE = 1;
    private static final int RESUME = 2;
    private static final int SEEK = 3;

    private MediaPlayer player;
    private boolean paused;

    /** The song in `file` played from its start; nothing, if it cannot be. */
    synchronized void play(String file) {
        stop();
        MediaPlayer playing = new MediaPlayer();
        playing.setAudioAttributes(new AudioAttributes.Builder()
            .setUsage(AudioAttributes.USAGE_MEDIA)
            .setContentType(AudioAttributes.CONTENT_TYPE_MUSIC)
            .build());
        playing.setOnCompletionListener(this::ended);
        try {
            playing.setDataSource(file);
            playing.prepare();
            playing.start();
        } catch (IOException | RuntimeException failed) {
            playing.release();
            return;
        }
        player = playing;
        paused = false;
    }

    synchronized void steer(int how, int ms) {
        if (player == null) {
            return;
        }
        switch (how) {
            case STOP -> stop();
            case PAUSE -> {
                player.pause();
                paused = true;
            }
            case RESUME -> {
                player.start();
                paused = false;
            }
            case SEEK -> player.seekTo(ms);
            default -> { }
        }
    }

    /** {0 nothing, 1 paused, 2 playing; where it is, in ms; how long it is}. */
    synchronized int[] heard() {
        if (player == null) {
            return new int[] {0, 0, 0};
        }
        int state = paused ? 1 : 2;
        return new int[] {state, player.getCurrentPosition(), Math.max(0, player.getDuration())};
    }

    synchronized void stop() {
        if (player != null) {
            player.release();
            player = null;
        }
    }

    private synchronized void ended(MediaPlayer finished) {
        if (finished == player) {
            stop();
        }
    }
}
