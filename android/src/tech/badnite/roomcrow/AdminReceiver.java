package tech.badnite.roomcrow;

import android.app.admin.DeviceAdminReceiver;

/** Needed only so the app can be made Device Owner (adb shell dpm set-device-owner ...). */
public class AdminReceiver extends DeviceAdminReceiver {
}
