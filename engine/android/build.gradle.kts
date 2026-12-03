import javax.inject.Inject

// TrailRider's 3D engine for the Android apps (TrailRider's apps/trailrider/android and LiftRadar's apps/liftradar/android),
// included by their settings.gradle.kts as :engine: the OpenGL ES renderer and shaders, look.json's numbers
// (Look.kt), the tile fetching, and the Rust core (core/trailrider-ffi) as a native library for each ABI with
// its Kotlin bindings, built before the module by cargo-ndk and uniffi-bindgen (see TrailRider's README, Android).
// The including build's version catalog has the plugins and libraries named here.
plugins {
    alias(libs.plugins.android.library)
    alias(libs.plugins.kotlin.compose)
}

val ndkVersionPinned = "27.1.12297006"
val coreDir = projectDir.resolve("../../core").canonicalFile

abstract class CoreLibrary : DefaultTask() {
    @get:Internal abstract val core: DirectoryProperty

    @get:InputFiles abstract val sources: ConfigurableFileCollection

    @get:Input abstract val ndkHome: Property<String>

    @get:OutputDirectory abstract val jniLibs: DirectoryProperty

    @get:OutputDirectory abstract val kotlin: DirectoryProperty

    @get:Inject abstract val exec: ExecOperations

    @TaskAction
    fun build() {
        val home = System.getProperty("user.home")
        val jni = jniLibs.get().asFile
        val kt = kotlin.get().asFile
        kt.deleteRecursively()
        exec.exec {
            workingDir = core.get().asFile
            // rustup's cargo, wherever it was installed.
            environment("PATH", listOf("$home/.cargo/bin", "/opt/homebrew/opt/rustup/bin", System.getenv("PATH")).joinToString(":"))
            environment("ANDROID_NDK_HOME", ndkHome.get())
            commandLine(
                "sh", "-c",
                """
                set -e
                cargo ndk -t arm64-v8a -t x86_64 -P 26 -o '$jni' build -p trailrider-ffi --release
                cargo run -q -p uniffi-bindgen -- generate --library target/aarch64-linux-android/release/libtrailrider_ffi.so \
                  --language kotlin --out-dir '$kt' --no-format
                """.trimIndent(),
            )
        }
    }
}

val coreLibrary = tasks.register<CoreLibrary>("coreLibrary") {
    description = "Builds the Rust core for Android and writes its Kotlin bindings."
    core.set(coreDir)
    sources.from(
        fileTree(coreDir) { include("Cargo.*", "rust-toolchain.toml", "*/Cargo.toml", "*/src/**", "*/uniffi.toml") },
        coreDir.resolve("../shared/look.json"),
    )
    val sdk = System.getenv("ANDROID_HOME") ?: "${System.getProperty("user.home")}/Library/Android/sdk"
    ndkHome.set("$sdk/ndk/$ndkVersionPinned")
    jniLibs.set(layout.buildDirectory.dir("core/jniLibs"))
    kotlin.set(layout.buildDirectory.dir("core/kotlin"))
}

// The same core built for this computer, for the apps' unit tests: JNA loads it from build/core/host
// (an app's test task sets -Djna.library.path to it and depends on this task).
abstract class CoreHostLibrary : DefaultTask() {
    @get:Internal abstract val core: DirectoryProperty

    @get:InputFiles abstract val sources: ConfigurableFileCollection

    @get:OutputDirectory abstract val host: DirectoryProperty

    @get:Inject abstract val exec: ExecOperations

    @TaskAction
    fun build() {
        val home = System.getProperty("user.home")
        val out = host.get().asFile
        out.deleteRecursively()
        out.mkdirs()
        exec.exec {
            workingDir = core.get().asFile
            environment("PATH", listOf("$home/.cargo/bin", "/opt/homebrew/opt/rustup/bin", System.getenv("PATH")).joinToString(":"))
            commandLine(
                "sh", "-c",
                "cargo build -p trailrider-ffi --release && cp target/release/libtrailrider_ffi.dylib target/release/libtrailrider_ffi.so '$out' 2>/dev/null; ls '$out' | grep -q trailrider_ffi",
            )
        }
    }
}

tasks.register<CoreHostLibrary>("coreHostLibrary") {
    description = "Builds the Rust core for this computer, for the unit tests."
    core.set(coreDir)
    sources.from(coreLibrary.map { it.sources })
    host.set(layout.buildDirectory.dir("core/host"))
}

android {
    namespace = "eu.liftradar.engine"
    compileSdk = 37
    ndkVersion = ndkVersionPinned

    defaultConfig {
        minSdk = 26
        // JNA and the core's bindings, kept in an app that shrinks its code.
        consumerProguardFiles("consumer-rules.pro")
        // Only the ABIs the Rust core is built for (cargo ndk above). JNA brings its own library for 32-bit
        // ARM, x86 and more; without this filter Play would offer the app to those phones and it would crash
        // on the first call into the core.
        ndk { abiFilters += listOf("arm64-v8a", "x86_64") }
    }

    buildFeatures {
        compose = true
        // BuildConfig.DEBUG, for the frame timings (Perf.kt).
        buildConfig = true
    }
}

androidComponents {
    onVariants { variant ->
        variant.sources.java?.addGeneratedSourceDirectory(coreLibrary, CoreLibrary::kotlin)
        variant.sources.jniLibs?.addGeneratedSourceDirectory(coreLibrary, CoreLibrary::jniLibs)
    }
}

dependencies {
    implementation(platform(libs.compose.bom))
    implementation(libs.compose.ui)
    // The places' names over a resort's view.
    implementation(libs.compose.foundation)
    // UniFFI's Kotlin calls the core through JNA.
    implementation(libs.jna) { artifact { type = "aar" } }
}
