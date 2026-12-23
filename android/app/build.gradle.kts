plugins {
    id("com.android.application")
}

android {
    namespace = "io.github.grazyping.grazysai"
    compileSdk = 36
    buildToolsVersion = "36.1.0"
    ndkVersion = "28.2.13676358"

    defaultConfig {
        applicationId = "io.github.grazyping.grazysai"
        minSdk = 29
        targetSdk = 36
        versionCode = 16843789
        versionName = "1.5.3"
        ndk {
            abiFilters += listOf("arm64-v8a")
        }
    }

    buildTypes {
        debug {
            isMinifyEnabled = false
        }
        release {
            isMinifyEnabled = false
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
}

dependencies {
    implementation("androidx.appcompat:appcompat:1.7.0")
    implementation("androidx.games:games-activity:4.4.2")
}

// GameActivity 2.0.2 тянул старые kotlin-stdlib-jdk7/jdk8 (с классами),
// а appcompat — новый stdlib. Ставим jdk7/jdk8 на пустые 1.8.x.
configurations.all {
    resolutionStrategy {
        force("org.jetbrains.kotlin:kotlin-stdlib-jdk7:1.8.20")
        force("org.jetbrains.kotlin:kotlin-stdlib-jdk8:1.8.20")
    }
}

// Generate the same offline manuals as desktop packages. Never copy the whole docs tree.
val helpAssets = layout.buildDirectory.dir("generated/grazysaiHelp")
val packageHelp by tasks.registering(Exec::class) {
    val repo = rootProject.projectDir.parentFile
    workingDir(repo)
    inputs.files(fileTree(repo.resolve("docs")), repo.resolve("README.md"),
        repo.resolve("LICENSE"), repo.resolve("tools/package-docs.py"))
    outputs.dir(helpAssets)
    val dest = helpAssets.get().dir("Documentation").asFile
    doFirst { dest.deleteRecursively() }
    commandLine(if (System.getProperty("os.name").startsWith("Windows")) "python" else "python3",
        "tools/package-docs.py", dest.absolutePath)
}
android.sourceSets["main"].assets.srcDir(helpAssets)
tasks.named("preBuild") { dependsOn(packageHelp) }
