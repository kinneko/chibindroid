package io.github.kinneko.chibindroid

/** What gives a text its readings and accents for [ChibiTts]. */
enum class ChibiReader {
    /** LexiBit-Yomi by sizumita: [ChibiModels.DICTIONARY] and [ChibiModels.LEXIBIT] (CC BY-SA 4.0). */
    LEXIBIT,

    /** chibi-yomi by simulacra-inc: [ChibiModels.YOMI] and, if there, [ChibiModels.WORDS] (Apache-2.0). */
    YOMI,
}
