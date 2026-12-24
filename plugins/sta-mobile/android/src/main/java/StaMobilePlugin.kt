package vn.stacloud.mobile

import android.app.Activity
import android.content.Intent
import android.content.pm.PackageManager
import android.content.pm.PackageInfo
import android.content.pm.Signature
import android.net.Uri
import android.os.Build
import android.provider.Settings
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Base64
import androidx.activity.result.ActivityResult
import androidx.core.content.FileProvider
import app.tauri.annotation.ActivityCallback
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import app.tauri.plugin.Invoke
import java.io.File
import java.security.KeyStore
import java.security.MessageDigest
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

@InvokeArg class ProtectArgs { lateinit var data:String; var decrypt:Boolean=false }
@InvokeArg class InstallArgs { lateinit var path:String; lateinit var version:String }
class StaUpdateFileProvider:FileProvider()
@TauriPlugin
class StaMobilePlugin(private val activity:Activity):Plugin(activity){
  // These legacy fields are required on Android 8.x (our minimum is API 26).
  // Keep suppression local to the guarded compatibility helpers.
  @Suppress("DEPRECATION")
  private fun legacySignatureFlags():Int = PackageManager.GET_SIGNATURES
  @Suppress("DEPRECATION")
  private fun legacyVersionCode(info:PackageInfo):Long = info.versionCode.toLong()
  @Suppress("DEPRECATION")
  private fun legacySigners(info:PackageInfo):Array<Signature>? = info.signatures
  private fun versionCode(info:PackageInfo):Long = if(Build.VERSION.SDK_INT>=28)info.longVersionCode else legacyVersionCode(info)
  private fun apkSigners(info:PackageInfo):Array<Signature>? = if(Build.VERSION.SDK_INT>=28)info.signingInfo?.apkContentsSigners else legacySigners(info)
  private val alias="sta-proxy-manager-credentials-v1"
  private fun key():SecretKey{
    val store=KeyStore.getInstance("AndroidKeyStore").apply{load(null)}
    if(!store.containsAlias(alias)){KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES,"AndroidKeyStore").apply{init(KeyGenParameterSpec.Builder(alias,KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT).setKeySize(256).setBlockModes(KeyProperties.BLOCK_MODE_GCM).setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE).setRandomizedEncryptionRequired(true).build());generateKey()}}
    return store.getKey(alias,null) as SecretKey
  }
  @Command fun protect(invoke:Invoke){try{val args=invoke.parseArgs(ProtectArgs::class.java);val bytes=Base64.decode(args.data,Base64.NO_WRAP);val cipher=Cipher.getInstance("AES/GCM/NoPadding");val result=if(args.decrypt){require(bytes.size>=29);cipher.init(Cipher.DECRYPT_MODE,key(),GCMParameterSpec(128,bytes.copyOfRange(0,12)));cipher.doFinal(bytes.copyOfRange(12,bytes.size))}else{cipher.init(Cipher.ENCRYPT_MODE,key());cipher.iv+cipher.doFinal(bytes)};invoke.resolve(JSObject().put("data",Base64.encodeToString(result,Base64.NO_WRAP)));bytes.fill(0);result.fill(0)}catch(e:Exception){invoke.reject("Android Keystore operation failed")}}
  @Command fun pickKey(invoke:Invoke){val intent=Intent(Intent.ACTION_OPEN_DOCUMENT).apply{type="*/*";addCategory(Intent.CATEGORY_OPENABLE)};startActivityForResult(invoke,intent,"keyResult")}
  @ActivityCallback fun keyResult(invoke:Invoke,result:ActivityResult){
    if(result.resultCode!=Activity.RESULT_OK){invoke.resolve(JSObject().put("text",null));return}
    try{val uri=result.data?.data?:throw IllegalArgumentException();val bytes=activity.contentResolver.openInputStream(uri)?.use{it.readBytesLimited(65537)}?:throw IllegalArgumentException();require(bytes.size<=65536);invoke.resolve(JSObject().put("text",bytes.toString(Charsets.UTF_8)));bytes.fill(0)}catch(e:Exception){invoke.reject("Cannot read SSH key. Maximum size is 64 KiB.")}
  }
  private fun java.io.InputStream.readBytesLimited(limit:Int):ByteArray{val out=java.io.ByteArrayOutputStream();val buffer=ByteArray(4096);while(out.size()<limit){val n=read(buffer,0,minOf(buffer.size,limit-out.size()));if(n<0)break;out.write(buffer,0,n)};return out.toByteArray()}
  @Command fun installApk(invoke:Invoke){try{
    val args=invoke.parseArgs(InstallArgs::class.java);val file=File(args.path).canonicalFile;val root=File(activity.cacheDir,"sta-updates").canonicalFile
    require(file.parentFile==root&&file.isFile&&file.extension=="apk")
    val flags=if(Build.VERSION.SDK_INT>=28)PackageManager.GET_SIGNING_CERTIFICATES else legacySignatureFlags()
    val archive=activity.packageManager.getPackageArchiveInfo(file.path,flags)?:throw IllegalArgumentException("Invalid APK")
    require(archive.packageName==activity.packageName){"APK package ID differs; data would not be preserved"}
    val current=activity.packageManager.getPackageInfo(activity.packageName,flags)
    val nextCode=versionCode(archive)
    val oldCode=versionCode(current)
    require(nextCode>oldCode&&archive.versionName==args.version){"APK version is not newer"}
    val newSigners=apkSigners(archive)
    val oldSigners=apkSigners(current)
    require(!newSigners.isNullOrEmpty()&&!oldSigners.isNullOrEmpty())
    fun signatures(signers:Array<android.content.pm.Signature>)=signers.map{Base64.encodeToString(MessageDigest.getInstance("SHA-256").digest(it.toByteArray()),Base64.NO_WRAP)}.toSet()
    require(signatures(newSigners!!)==signatures(oldSigners!!)){"APK signing certificate differs"}
    if(Build.VERSION.SDK_INT>=26&&!activity.packageManager.canRequestPackageInstalls()){activity.startActivity(Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES,Uri.parse("package:${activity.packageName}")));invoke.reject("Allow this app to install updates, then tap Install again. No browser is required.");return}
    val uri=FileProvider.getUriForFile(activity,"${activity.packageName}.sta.files",file)
    activity.startActivity(Intent(Intent.ACTION_VIEW).setDataAndType(uri,"application/vnd.android.package-archive").addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION));invoke.resolve(JSObject().put("installerOpened",true))
  }catch(e:Exception){invoke.reject(e.message?:"Cannot install APK update")}}
}
