import java.util.Properties

plugins {
    id("com.android.application")
}

// Play upload key (docs/01 §8): apps/android/key.properties and upload.jks, both git-ignored and
// 0600. Without them, prod release builds use the debug key.
val uploadKey = rootProject.file("key.properties").takeIf { it.exists() }?.let { f ->
    Properties().apply { f.inputStream().use { load(it) } }
}

android {
    namespace = "com.ctbrowser"
    compileSdk = 37
    ndkVersion = "27.0.12077973"

    defaultConfig {
        applicationId = "com.ctbrowser"
        minSdk = 24
        targetSdk = 36
        versionName = "1.0.7"
        // docs/06 §16: 100000 + major×10000 + minor×100 + patch (1.0.0 → 110000). Above every
        // Flutter build and the size-check bundles 11001–11002 already in Play.
        versionCode = versionName!!.split(".").map(String::toInt).let { (major, minor, patch) ->
            require(minor < 100 && patch < 100) { "minor and patch stay below 100 (docs/06 §16)" }
            100000 + major * 10000 + minor * 100 + patch
        }
        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
    }

    signingConfigs {
        if (uploadKey != null) create("upload") {
            storeFile = rootProject.file(uploadKey.getProperty("storeFile"))
            storePassword = uploadKey.getProperty("storePassword")
            keyAlias = uploadKey.getProperty("keyAlias")
            keyPassword = uploadKey.getProperty("keyPassword")
        }
    }

    // docs/06 §13.1. `dev` installs beside the real app, so device tests never touch its data.
    flavorDimensions += "env"
    productFlavors {
        create("dev") {
            dimension = "env"
            applicationIdSuffix = ".dev"
            manifestPlaceholders["appLabel"] = "CT Dev"
            buildConfigField("String", "FLAVOR_NAME", "\"Dev\"")
            buildConfigField("boolean", "MEASURE", "true")   // core.Bench (docs/09 §8)
            // Always the debug key: the dev app on test phones keeps updating over itself.
            signingConfig = signingConfigs.getByName("debug")
        }
        create("prod") {
            dimension = "env"
            manifestPlaceholders["appLabel"] = "CTBrowser"
            buildConfigField("String", "FLAVOR_NAME", "\"Prod\"")
            buildConfigField("boolean", "MEASURE", "false")
            // Release builds go to Play with the upload key; debug builds keep the debug key.
            signingConfig = signingConfigs.findByName("upload") ?: signingConfigs.getByName("debug")
        }
    }

    buildFeatures { buildConfig = true }

    sourceSets {
        getByName("debug") { jniLibs.directories.add(jniOut("debug").path) }
        getByName("release") { jniLibs.directories.add(jniOut("release").path) }
    }

    buildTypes {
        release {
            // Signing comes from the flavour: dev = debug key, prod = upload key (docs/01 §8).
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    // The 13 languages of tool/locales.json. "in" is Android's resource code for Indonesian
    // (values-in); locales_config.xml says "id". values-es and values-pt hold Latin American
    // Spanish and Brazilian Portuguese for every Spanish and Portuguese device.
    androidResources {
        localeFilters += listOf("en", "in", "es", "pt", "de", "fr", "ru", "tr", "ja", "ko", "hi", "vi", "ar")
    }

    // The language can be picked in the app (Settings → Language), so every install carries all
    // languages instead of Play's per-device language split (docs/06 §11).
    bundle { language { enableSplit = false } }

    splits {
        abi {
            // One APK per ABI for local builds. A bundle is split by Play itself, and AGP refuses
            // to build one while APK splits are on (issuetracker 402800800).
            isEnable = gradle.startParameter.taskNames.none { it.contains("bundle", ignoreCase = true) }
            reset()
            include("arm64-v8a", "armeabi-v7a", "x86_64")
            isUniversalApk = false
        }
    }

    packaging {
        // .so stored uncompressed and loaded from the APK, not extracted on install: Play's download
        // is the same 2.64 MB either way, the installed app is smaller (docs/09 §8.4).
        jniLibs { useLegacyPackaging = false }
        // AndroidX's copies of Apache 2.0: About has the text (licenses.json).
        resources.excludes += listOf("META-INF/*.version", "META-INF/androidx/**/LICENSE.txt", "kotlin/**", "DebugProbesKt.bin")
    }
}

dependencies {
    implementation("androidx.webkit:webkit:1.18.0")
    // ComponentActivity's enableEdgeToEdge, and the latest of what Play services build on (Play
    // Console flags the fragment 1.1.0 and activity 1.0.0 they ask for).
    implementation("androidx.activity:activity:1.13.1")
    implementation("androidx.core:core:1.20.0")
    implementation("androidx.fragment:fragment:1.9.2")
    implementation("com.google.android.gms:play-services-basement:18.12.1")
    // Google Play's rating dialog (docs/06 §18).
    implementation("com.google.android.play:review:2.0.2")
    implementation("androidx.recyclerview:recyclerview:1.4.0")
    implementation("androidx.swiperefreshlayout:swiperefreshlayout:1.2.0")

    // Tests only, never in the APK: Stores on the JVM with a fake core (org.json replaces the
    // Android stub), and the bridge and WebView on a device or emulator.
    testImplementation("junit:junit:4.13.2")
    testImplementation("org.json:json:20260814")
    androidTestImplementation("androidx.test:runner:1.7.0")
    androidTestImplementation("androidx.test.ext:junit:1.3.0")
}

// libct_core.so per ABI from rust/ with cargo-ndk (docs/01 §7.3). Release builds use the
// release profile (ADR-11, ADR-14); debug builds the small dev profile. Each build type has its
// own folder: with one shared folder, a run that builds both (tests + lint + release) could
// package the 13 MB unoptimized library in the release APK.
val rustDir = rootProject.projectDir.resolve("../../rust")
fun jniOut(profile: String) = layout.buildDirectory.dir("rustJniLibs/$profile").get().asFile

fun cargoNdk(profile: String) = tasks.register<Exec>("buildRust${profile.replaceFirstChar { it.uppercase() }}") {
    workingDir = rustDir
    environment("ANDROID_NDK_HOME", androidComponents.sdkComponents.sdkDirectory.get().asFile.resolve("ndk/27.0.12077973").path)
    commandLine(
        "cargo", "ndk",
        "-t", "arm64-v8a", "-t", "armeabi-v7a", "-t", "x86_64",
        "--platform", "24",
        "-o", jniOut(profile).path,
        "build",
        // cargo-ndk copies from target/<triple>/release only with --release; --profile release
        // builds there but copies the stale debug library.
        *(if (profile == "release") arrayOf("--release") else emptyArray()),
    )
}

val buildRustRelease = cargoNdk("release")
val buildRustDebug = cargoNdk("debug")

tasks.configureEach {
    if (name.startsWith("merge") && name.endsWith("JniLibFolders")) {
        dependsOn(if (name.contains("Release")) buildRustRelease else buildRustDebug)
    }
}
