package tech.badnite.roomcrow;

import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;

/** Best effort: Android 10+ may block background activity starts; set the app as default Home to be sure. */
public class BootReceiver extends BroadcastReceiver {
    @Override
    public void onReceive(Context c, Intent i) {
        try {
            Intent s = new Intent(c, SetupActivity.class).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
            c.startActivity(s); // SetupActivity forwards to DisplayActivity when a server is saved
        } catch (Exception ignored) {
        }
    }
}
