package com.kreativekompas.kompanion;

import android.Manifest;
import android.app.Activity;
import android.content.pm.PackageManager;
import android.net.Uri;
import android.os.Build.VERSION;
import android.webkit.PermissionRequest;
import android.webkit.WebChromeClient;

import java.util.concurrent.atomic.AtomicReference;

/**
 * The permissions the app asks Android for: notifications at the start, and
 * the microphone when a page of the server wants to record a voice message.
 */
public final class Permissions extends WebChromeClient {
    /** Android 13 (API 33): the notification permission exists. */
    private static final int TIRAMISU = 33;
    /** Request code of the notification permission. */
    private static final int ASK_NOTIFICATIONS = 1;
    /** Request code of the microphone permission. */
    private static final int ASK_MICROPHONE = 2;

    /** The activity that shows the web view. */
    private final Activity activity;
    /** The server URL; only its pages may use the microphone. */
    private final String server;
    /** A page's microphone request waiting for Android's answer. */
    private final AtomicReference<PermissionRequest> waiting =
        new AtomicReference<>();

    /**
     * Permissions for the main activity.
     *
     * @param owner the activity that shows the web view
     * @param serverUrl the chosen server's URL
     */
    public Permissions(final Activity owner, final String serverUrl) {
        super();
        activity = owner;
        server = serverUrl;
    }

    /** Android 13 and later: ask once for the notification permission. */
    public void notifications() {
        if (VERSION.SDK_INT >= TIRAMISU
            && activity.checkSelfPermission(
                Manifest.permission.POST_NOTIFICATIONS)
                != PackageManager.PERMISSION_GRANTED) {
            activity.requestPermissions(
                new String[] {Manifest.permission.POST_NOTIFICATIONS},
                ASK_NOTIFICATIONS);
        }
    }

    /**
     * A page asked for the microphone: only the server's own pages, and only
     * for audio, are let through (asking Android first when needed).
     *
     * @param request the page's request
     */
    @Override
    public void onPermissionRequest(final PermissionRequest request) {
        final String[] resources = request.getResources();
        final Uri origin = request.getOrigin();
        final boolean audioOnly = resources.length == 1
            && PermissionRequest.RESOURCE_AUDIO_CAPTURE.equals(resources[0]);
        final boolean allowed = audioOnly
            && origin.toString().startsWith(server);
        activity.runOnUiThread(() -> decide(request, allowed));
    }

    /**
     * Android's answer to a permission question of the activity.
     *
     * @param code the request code
     * @param results the answers, in the order asked
     */
    public void result(final int code, final int[] results) {
        if (code == ASK_MICROPHONE) {
            answer(waiting.getAndSet(null), results);
        }
    }

    /**
     * Grants or refuses the request that waited for Android's answer.
     *
     * @param request the waiting request, or null when none waited
     * @param results Android's answers, in the order asked
     */
    private static void answer(final PermissionRequest request,
            final int[] results) {
        if (request != null) {
            final boolean yes = results.length > 0
                && results[0] == PackageManager.PERMISSION_GRANTED;
            if (yes) {
                request.grant(request.getResources());
            } else {
                request.deny();
            }
        }
    }

    /**
     * Grants, refuses or asks Android about one microphone request.
     *
     * @param request the page's request
     * @param allowed whether the page and its resources may use the microphone
     */
    private void decide(final PermissionRequest request,
            final boolean allowed) {
        final boolean have = activity.checkSelfPermission(
            Manifest.permission.RECORD_AUDIO)
            == PackageManager.PERMISSION_GRANTED;
        if (allowed && have) {
            request.grant(request.getResources());
        } else if (allowed) {
            final PermissionRequest older = waiting.getAndSet(request);
            if (older != null) {
                older.deny();
            }
            activity.requestPermissions(
                new String[] {Manifest.permission.RECORD_AUDIO},
                ASK_MICROPHONE);
        } else {
            request.deny();
        }
    }
}
