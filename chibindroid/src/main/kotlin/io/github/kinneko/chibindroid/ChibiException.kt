package io.github.kinneko.chibindroid

/** A call into chibi-runtime failed: a model that could not be read, a closed engine, a voice that does not exist. */
class ChibiException(message: String) : RuntimeException(message)
