import org.jetbrains.kotlin.gradle.tasks.KotlinCompile

buildscript {
    repositories {
        google()
        mavenCentral()
    }
    dependencies {
        classpath("com.android.tools.build:gradle:9.3.1")
        classpath("org.jetbrains.kotlin:kotlin-gradle-plugin:2.2.10")
    }
}

allprojects {
    repositories {
        google()
        mavenCentral()
    }
    // Kotlin 2.2 cannot serialize source paths relative to a project on a
    // different Windows drive (Cargo registry C:, app F:). Keep incremental
    // compilation for modules on the same drive; Gradle output caching remains.
    val sourceRoot = projectDir.toPath().toAbsolutePath().root
    val appRoot = rootProject.projectDir.toPath().toAbsolutePath().root
    if (sourceRoot != appRoot) {
        tasks.withType<KotlinCompile>().configureEach {
            incremental = false
        }
        logger.lifecycle("Kotlin: incremental cache disabled for $path (source drive $sourceRoot, project drive $appRoot)")
    }
}

tasks.register("clean").configure {
    delete("build")
}

