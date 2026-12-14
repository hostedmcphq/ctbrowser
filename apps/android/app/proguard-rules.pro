# JNI entry points: Rust looks these up by name (docs/03 §10.2).
-keep class com.ctbrowser.core.CtCore { native <methods>; }
# Called from page JavaScript (docs/07 §4.1).
-keepclassmembers class * { @android.webkit.JavascriptInterface <methods>; }
