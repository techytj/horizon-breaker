    // (put into miniquad's MainActivity by build-apk.sh)
    // the remote and the controller go to the game first (ShieldPad), before the view
    @Override
    public boolean dispatchKeyEvent(KeyEvent e) {
        if (rust.horizonbreaker2.ShieldPad.handleKey(e)) {
            return true;
        }
        return super.dispatchKeyEvent(e);
    }

    @Override
    public boolean dispatchGenericMotionEvent(MotionEvent e) {
        if (rust.horizonbreaker2.ShieldPad.handleMotion(e)) {
            return true;
        }
        return super.dispatchGenericMotionEvent(e);
    }

    // the in-app updater: open Android's installer on the downloaded APK (ApkProvider)
    public int installApk(String path) {
        return rust.horizonbreaker2.ApkProvider.install(this, path);
    }
