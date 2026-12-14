package tech.badnite.roomcrow;

import android.app.Activity;
import android.app.admin.DevicePolicyManager;
import android.content.ComponentName;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.os.Build;

/** Kiosk lock: lock task (screen pinning, or full lock when Device Owner). */
final class Kiosk {
    private static DevicePolicyManager dpm(Context c) {
        return (DevicePolicyManager) c.getSystemService(Context.DEVICE_POLICY_SERVICE);
    }

    private static ComponentName admin(Context c) {
        return new ComponentName(c, AdminReceiver.class);
    }

    /** On by default once a server is paired; the user can turn it off in Settings. */
    static boolean enabled(Context c) {
        return Cfg.has(c) && Cfg.p(c).getBoolean("kiosk", true);
    }

    static void setEnabled(Context c, boolean on) {
        Cfg.p(c).edit().putBoolean("kiosk", on).apply();
    }

    static boolean isOwner(Context c) {
        try { return dpm(c).isDeviceOwnerApp(c.getPackageName()); } catch (Exception e) { return false; }
    }

    /** Owner-only policies: whitelist this app, no system UI, no keyguard, this app is the permanent Home. */
    private static void ownerPolicies(Context c) {
        DevicePolicyManager d = dpm(c);
        ComponentName a = admin(c);
        try { d.setLockTaskPackages(a, new String[] { c.getPackageName() }); } catch (Exception ignored) { }
        if (Build.VERSION.SDK_INT >= 28) {
            try { d.setLockTaskFeatures(a, DevicePolicyManager.LOCK_TASK_FEATURE_NONE); } catch (Exception ignored) { }
        }
        if (Build.VERSION.SDK_INT >= 23) {
            try { d.setStatusBarDisabled(a, true); } catch (Exception ignored) { }
            try { d.setKeyguardDisabled(a, true); } catch (Exception ignored) { }
        }
        try {
            IntentFilter f = new IntentFilter(Intent.ACTION_MAIN);
            f.addCategory(Intent.CATEGORY_HOME);
            f.addCategory(Intent.CATEGORY_DEFAULT);
            d.addPersistentPreferredActivity(a, f, new ComponentName(c, SetupActivity.class));
        } catch (Exception ignored) { }
    }

    /** Call from onResume / focus change; safe to repeat. */
    static void lock(Activity a) {
        if (!enabled(a)) return;
        if (isOwner(a)) ownerPolicies(a);
        try { a.startLockTask(); } catch (Exception ignored) { }
    }

    static void unlock(Activity a) {
        try { a.stopLockTask(); } catch (Exception ignored) { }
    }

    /** Releases device-owner mode so the device is not stuck in kiosk. */
    static boolean removeOwner(Activity a) {
        if (!isOwner(a)) return false;
        unlock(a);
        DevicePolicyManager d = dpm(a);
        ComponentName c = admin(a);
        if (Build.VERSION.SDK_INT >= 23) {
            try { d.setStatusBarDisabled(c, false); } catch (Exception ignored) { }
            try { d.setKeyguardDisabled(c, false); } catch (Exception ignored) { }
        }
        try { d.clearPackagePersistentPreferredActivities(c, a.getPackageName()); } catch (Exception ignored) { }
        try { d.setLockTaskPackages(c, new String[0]); } catch (Exception ignored) { }
        try { d.clearDeviceOwnerApp(a.getPackageName()); } catch (Exception e) { return false; }
        return true;
    }
}
