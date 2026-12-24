package vn.stacloud.build;

import com.android.apksig.ApkVerifier;
import java.io.File;

/** Build-host helper only; never packaged into the Android application. */
public final class StaApkVerifier {
    public static void main(String[] args) throws Exception {
        if (args.length != 2) {
            throw new IllegalArgumentException("Usage: StaApkVerifier app.apk app.apk.idsig");
        }
        File apk = new File(args[0]);
        File idsig = new File(args[1]);
        if (!apk.isFile() || !idsig.isFile() || idsig.length() == 0) {
            throw new IllegalArgumentException("APK and non-empty V4 .idsig are required");
        }
        ApkVerifier.Result result = new ApkVerifier.Builder(apk)
            .setMinCheckedPlatformVersion(26)
            .setV4SignatureFile(idsig)
            .build().verify();
        System.out.println("APK signing: verified=" + result.isVerified()
            + ", V1=" + result.isVerifiedUsingV1Scheme()
            + ", V2=" + result.isVerifiedUsingV2Scheme()
            + ", V3=" + result.isVerifiedUsingV3Scheme()
            + ", V3.1=" + result.isVerifiedUsingV31Scheme()
            + ", V4=" + result.isVerifiedUsingV4Scheme());
        if (!result.isVerified() || result.isVerifiedUsingV1Scheme()
            || !result.isVerifiedUsingV2Scheme() || !result.isVerifiedUsingV3Scheme()
            || result.isVerifiedUsingV31Scheme() || !result.isVerifiedUsingV4Scheme()) {
            for (Object error : result.getErrors()) System.err.println(error);
            throw new IllegalStateException("APK must verify with V2+V3+V4, without V1/V3.1");
        }
    }
}
