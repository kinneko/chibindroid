plugins {
    id("com.android.library")
    id("org.jetbrains.kotlin.android")
}

android {
    namespace = "io.github.kinneko.chibindroid"
    compileSdk = 35

    defaultConfig {
        minSdk = 26
        consumerProguardFiles("consumer-rules.pro")
        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    kotlinOptions {
        jvmTarget = "17"
    }
    sourceSets["main"].jniLibs.srcDir(layout.buildDirectory.dir("rustJniLibs"))
}

// libchibindroid.so from rust/ (rust/build.sh, with Cargo and the NDK). The NDK comes from ANDROID_NDK_HOME, else the
// one Android Gradle finds (ndk.dir / the SDK's ndk folder).
val abis = (findProperty("chibindroid.abis") as String? ?: "arm64-v8a").split(",").map { it.trim() }.filter { it.isNotEmpty() }
val rustDir = rootProject.file("rust")
val cargoBuild by tasks.registering(Exec::class) {
    description = "Builds libchibindroid.so with Cargo for ${abis.joinToString()}"
    val out = layout.buildDirectory.dir("rustJniLibs")
    inputs.dir(rustDir.resolve("src"))
    inputs.dir(rustDir.resolve("lexibit-runtime"))
    inputs.files(rustDir.resolve("Cargo.toml"), rustDir.resolve("Cargo.lock"), rustDir.resolve("build.sh"))
    inputs.property("abis", abis)
    outputs.dir(out)
    workingDir = rustDir
    commandLine(listOf("bash", "build.sh", out.get().asFile.absolutePath) + abis)
    doFirst {
        if (System.getenv("ANDROID_NDK_HOME") == null) environment("ANDROID_NDK_HOME", android.ndkDirectory.absolutePath)
    }
}
tasks.named("preBuild") { dependsOn(cargoBuild) }

dependencies {
    testImplementation("junit:junit:4.13.2")
    androidTestImplementation("androidx.test:runner:1.6.2")
    androidTestImplementation("androidx.test.ext:junit:1.2.1")
}
