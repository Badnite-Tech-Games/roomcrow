package tech.badnite.roomcrow;

import android.content.Context;
import android.content.SharedPreferences;

import java.net.URI;

/** Saved server choice + kiosk PIN. */
final class Cfg {
    static final int DEFAULT_PORT = 8787;

    static SharedPreferences p(Context c) {
        return c.getSharedPreferences("roomcrow", Context.MODE_PRIVATE);
    }

    static boolean has(Context c) {
        return !p(c).getString("host", "").isEmpty();
    }

    static String hostPort(Context c) {
        SharedPreferences p = p(c);
        String h = p.getString("host", "");
        if (h.contains(":")) h = "[" + h + "]";
        return h + ":" + p.getInt("port", DEFAULT_PORT);
    }

    static String url(Context c) {
        SharedPreferences p = p(c);
        return (p.getBoolean("tls", true) ? "https" : "http") + "://" + hostPort(c)
                + p.getString("path", "/display");
    }

    static String pin(Context c) {
        return p(c).getString("pin", "");
    }

    static void setPin(Context c, String pin) {
        p(c).edit().putString("pin", pin).apply();
    }

    /** Kiosk PIN as set in the panel (Settings > Security), stored as salt + SHA-256; 1234 until the server sends one. */
    static final String DEFAULT_KIOSK_PIN = "1234";

    static void setKioskPin(Context c, String salt, String hash, boolean isDefault) {
        p(c).edit().putString("kp_salt", salt).putString("kp_hash", hash).putBoolean("kp_default", isDefault).remove("pincode").apply();
    }

    static boolean kioskPinOk(Context c, String pin) {
        String salt = p(c).getString("kp_salt", ""), hash = p(c).getString("kp_hash", "");
        if (pin == null || pin.isEmpty()) return false;
        if (hash.isEmpty()) return DEFAULT_KIOSK_PIN.equals(pin);
        return MessageDigestHex.sha256(salt + ":" + pin).equals(hash);
    }

    static boolean kioskPinIsDefault(Context c) {
        return p(c).getString("kp_hash", "").isEmpty() || p(c).getBoolean("kp_default", true);
    }

    static final class MessageDigestHex {
        static String sha256(String s) {
            try {
                byte[] d = java.security.MessageDigest.getInstance("SHA-256").digest(s.getBytes("UTF-8"));
                StringBuilder b = new StringBuilder();
                for (byte x : d) b.append(String.format("%02x", x));
                return b.toString();
            } catch (Exception e) {
                return "";
            }
        }
    }

    static void save(Context c, String host, int port, boolean tls, String pin, String path) {
        p(c).edit().putString("host", host).putInt("port", port).putBoolean("tls", tls)
                .putString("pin", pin == null ? "" : pin)
                .putString("path", path == null || path.isEmpty() ? "/display" : path).apply();
    }

    /** Accepts "192.168.1.10", "host:8787" or a full http(s) URL. Returns false if unparsable. */
    static boolean saveManual(Context c, String input) {
        try {
            String s = input.trim();
            if (s.isEmpty()) return false;
            boolean full = s.contains("://");
            if (!full) s = "https://" + s;
            URI u = new URI(s);
            String host = u.getHost();
            if (host == null || host.isEmpty()) return false;
            if (host.startsWith("[")) host = host.substring(1, host.length() - 1);
            boolean tls = !"http".equalsIgnoreCase(u.getScheme());
            int port = u.getPort() > 0 ? u.getPort() : (full ? (tls ? 443 : 80) : DEFAULT_PORT);
            SharedPreferences p = p(c);
            boolean same = host.equals(p.getString("host", "")) && port == p.getInt("port", 0);
            save(c, host, port, tls, same ? pin(c) : "", "/display");
            return true;
        } catch (Exception e) {
            return false;
        }
    }
}
