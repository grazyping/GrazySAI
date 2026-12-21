package io.github.grazyping.grazysai;

import android.app.Activity;
import android.content.ContentResolver;
import android.content.Context;
import android.content.Intent;
import android.database.Cursor;
import android.net.Uri;
import android.provider.DocumentsContract;
import android.provider.OpenableColumns;
import android.util.Log;
import android.view.MotionEvent;
import android.view.PointerIcon;

import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.InputStream;
import java.io.OutputStream;
import java.util.Map;
import java.util.concurrent.ConcurrentHashMap;

import com.google.androidgamesdk.GameActivity;

/** GameActivity с системным SAF-пикером и возвратом результата в Rust. */
public class SafActivity extends GameActivity {
    private static final Map<Integer, String> SAVE_NAMES = new ConcurrentHashMap<>();
    private static volatile boolean hidePointerIcon = false;

    static {
        System.loadLibrary("grazysai");
    }

    private static native void nativeSafResult(int request, String uri, String name, String location, int flags);
    private static native void nativeSafCancel(int request);

    /**
     * Hide the system mouse/stylus pointer while the app draws its own brush cursor
     * over the canvas. The flag is read by PointerIconSurfaceView on every pointer
     * icon resolution, so moving back to the panels restores the default arrow.
     */
    public static void setPointerVisible(Activity activity, boolean visible) {
        if (activity == null) {
            return;
        }
        activity.runOnUiThread(() -> hidePointerIcon = !visible);
    }

    @Override
    protected GameActivity.InputEnabledSurfaceView createSurfaceView() {
        return new PointerIconSurfaceView(this);
    }

    private final class PointerIconSurfaceView extends GameActivity.InputEnabledSurfaceView {
        PointerIconSurfaceView(SafActivity activity) {
            super(activity);
        }

        @Override
        public PointerIcon onResolvePointerIcon(MotionEvent event, int pointerIndex) {
            if (hidePointerIcon) {
                return PointerIcon.getSystemIcon(getContext(), PointerIcon.TYPE_NULL);
            }
            return super.onResolvePointerIcon(event, pointerIndex);
        }
    }

    public static void openUrl(Activity activity, String url) {
        if (activity == null || url == null || url.isEmpty()) {
            return;
        }
        activity.runOnUiThread(() -> {
            try {
                Intent intent = new Intent(Intent.ACTION_VIEW, Uri.parse(url));
                intent.addCategory(Intent.CATEGORY_BROWSABLE);
                activity.startActivity(intent);
            } catch (RuntimeException e) {
                Log.w("GrazySAI", "Cannot open URL: " + url, e);
            }
        });
    }

    /** Заблокировать (заморозить текущую) или снять блокировку ориентации экрана. */
    public static void lockOrientation(Activity activity, boolean locked) {
        if (activity == null) {
            return;
        }
        activity.runOnUiThread(() -> {
            try {
                activity.setRequestedOrientation(locked
                        ? android.content.pm.ActivityInfo.SCREEN_ORIENTATION_LOCKED
                        : android.content.pm.ActivityInfo.SCREEN_ORIENTATION_FULL_SENSOR);
            } catch (RuntimeException e) {
                Log.w("GrazySAI", "Cannot set orientation lock", e);
            }
        });
    }

    public static void open(Activity activity, int request, String mimeTypes, String suggested) {
        activity.runOnUiThread(() -> {
            Intent intent = new Intent(Intent.ACTION_OPEN_DOCUMENT);
            intent.addCategory(Intent.CATEGORY_OPENABLE);
            intent.setType("*/*");
            if (mimeTypes != null && !mimeTypes.isEmpty()) {
                String[] parts = mimeTypes.split(",");
                if (parts.length == 1) {
                    intent.setType(parts[0]);
                } else {
                    intent.putExtra(Intent.EXTRA_MIME_TYPES, parts);
                }
            }
            intent.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION
                    | Intent.FLAG_GRANT_PERSISTABLE_URI_PERMISSION);
            try {
                activity.startActivityForResult(intent, request);
            } catch (RuntimeException e) {
                nativeSafCancel(request);
            }
        });
    }

    public static void save(Activity activity, int request, String mimeType, String suggested) {
        SAVE_NAMES.put(request, suggested);
        activity.runOnUiThread(() -> {
            Intent intent = new Intent(Intent.ACTION_CREATE_DOCUMENT);
            intent.addCategory(Intent.CATEGORY_OPENABLE);
            intent.setType(mimeType == null || mimeType.isEmpty() ? "application/octet-stream" : mimeType);
            if (suggested != null && !suggested.isEmpty()) {
                intent.putExtra(Intent.EXTRA_TITLE, suggested);
            }
            intent.addFlags(Intent.FLAG_GRANT_WRITE_URI_PERMISSION
                    | Intent.FLAG_GRANT_READ_URI_PERMISSION
                    | Intent.FLAG_GRANT_PERSISTABLE_URI_PERMISSION);
            try {
                activity.startActivityForResult(intent, request);
            } catch (RuntimeException e) {
                SAVE_NAMES.remove(request);
                nativeSafCancel(request);
            }
        });
    }

    @Override
    protected void onActivityResult(int request, int result, Intent data) {
        super.onActivityResult(request, result, data);
        Uri uri = data == null ? null : data.getData();
        if (result != RESULT_OK || uri == null) {
            SAVE_NAMES.remove(request);
            nativeSafCancel(request);
            return;
        }
        String wanted = SAVE_NAMES.remove(request);
        if (wanted != null && !wanted.isEmpty()) {
            String actual = displayName(uri);
            // Keep the user's chosen name and any provider collision suffix.
            // Only undo the automatic .bin suffix on the unchanged suggestion.
            if ((wanted + ".bin").equals(actual)) {
                if (!canRename(uri)) {
                    Log.w("GrazySAI", "SAF provider does not support rename: " + actual);
                } else {
                    try {
                        Uri renamed = DocumentsContract.renameDocument(getContentResolver(), uri, wanted);
                        if (renamed != null) {
                            uri = renamed;
                            String after = displayName(uri);
                            if (!wanted.equals(after)) {
                                Log.w("GrazySAI", "SAF rename left name " + after + ", wanted " + wanted);
                            }
                        } else {
                            Log.w("GrazySAI", "SAF rename returned null for " + actual);
                        }
                    } catch (Exception e) {
                        Log.w("GrazySAI", "SAF rename failed for " + actual, e);
                    }
                }
            }
        }
        try {
            int flags = data.getFlags()
                    & (Intent.FLAG_GRANT_READ_URI_PERMISSION | Intent.FLAG_GRANT_WRITE_URI_PERMISSION);
            getContentResolver().takePersistableUriPermission(uri, flags);
        } catch (RuntimeException ignored) {
            // Не все провайдеры поддерживают persistable-разрешения; на время сеанса хватает выданного.
        }
        nativeSafResult(request, uri.toString(), displayName(uri), displayLocation(uri), data.getFlags());
    }

    /** Человекочитаемое внешнее расположение документа; для неизвестных Provider — его имя. */
    private String displayLocation(Uri uri) {
        try {
            String authority = uri.getAuthority();
            String id = DocumentsContract.getDocumentId(uri);
            if (id != null && !id.isEmpty()) {
                if (id.startsWith("raw:")) {
                    return Uri.decode(id.substring(4));
                }
                if (id.startsWith("/")) {
                    return id;
                }
                if ("com.android.externalstorage.documents".equals(authority)) {
                    int colon = id.indexOf(':');
                    if (colon > 0) {
                        String volume = id.substring(0, colon);
                        String rest = Uri.decode(id.substring(colon + 1)).replace('\\', '/');
                        String root = "primary".equals(volume)
                                ? "/storage/emulated/0"
                                : "/storage/" + volume;
                        return rest.isEmpty() ? root : root + "/" + rest;
                    }
                }
            }
        } catch (RuntimeException ignored) {
        }
        return displayName(uri);
    }

    private String displayName(Uri uri) {
        try (Cursor c = getContentResolver().query(uri, new String[]{OpenableColumns.DISPLAY_NAME},
                null, null, null)) {
            if (c != null && c.moveToFirst()) {
                int i = c.getColumnIndex(OpenableColumns.DISPLAY_NAME);
                if (i >= 0) {
                    String name = c.getString(i);
                    if (name != null && !name.isEmpty()) {
                        return name;
                    }
                }
            }
        } catch (RuntimeException ignored) {
        }
        String last = uri.getLastPathSegment();
        return last == null || last.isEmpty() ? "document" : last;
    }

    /** Проверить флаг Provider; если флаги недоступны — попробовать переименовать. */
    private boolean canRename(Uri uri) {
        try (Cursor c = getContentResolver().query(uri,
                new String[]{DocumentsContract.Document.COLUMN_FLAGS}, null, null, null)) {
            if (c != null && c.moveToFirst()) {
                int i = c.getColumnIndex(DocumentsContract.Document.COLUMN_FLAGS);
                if (i >= 0) {
                    return (c.getInt(i) & DocumentsContract.Document.FLAG_SUPPORTS_RENAME) != 0;
                }
            }
        } catch (RuntimeException ignored) {
        }
        return true;
    }

    /** Скопировать выбранный URI в обычный файл; null — успех, иначе текст ошибки. */
    public static String copyToPath(Context context, String uri, String path) {
        try (InputStream in = context.getContentResolver().openInputStream(Uri.parse(uri));
             OutputStream out = new FileOutputStream(path)) {
            if (in == null) {
                return "input stream is null";
            }
            byte[] buf = new byte[64 * 1024];
            int n;
            while ((n = in.read(buf)) > 0) {
                out.write(buf, 0, n);
            }
            return null;
        } catch (Exception e) {
            return e.toString();
        }
    }

    /** Скопировать обычный файл в URI, созданный ACTION_CREATE_DOCUMENT; null — успех. */
    public static String copyFromPath(Context context, String uri, String path) {
        try (InputStream in = new FileInputStream(path);
             OutputStream out = context.getContentResolver().openOutputStream(Uri.parse(uri), "wt")) {
            if (out == null) {
                return "output stream is null";
            }
            byte[] buf = new byte[64 * 1024];
            int n;
            while ((n = in.read(buf)) > 0) {
                out.write(buf, 0, n);
            }
            return null;
        } catch (Exception e) {
            return e.toString();
        }
    }
}
