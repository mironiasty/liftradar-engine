package eu.liftradar.trailrider.engine

import android.opengl.GLES30.*
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.nio.FloatBuffer

// Small helpers over OpenGL ES 3.0: programs, buffers and the float textures data is read from.

class Program(vertex: String, fragment: String) {
    val id: Int
    private val locations = HashMap<String, Int>()

    init {
        val vs = compile(GL_VERTEX_SHADER, vertex)
        val fs = compile(GL_FRAGMENT_SHADER, fragment)
        id = glCreateProgram()
        glAttachShader(id, vs)
        glAttachShader(id, fs)
        glLinkProgram(id)
        val ok = IntArray(1)
        glGetProgramiv(id, GL_LINK_STATUS, ok, 0)
        check(ok[0] == GL_TRUE) { "link: ${glGetProgramInfoLog(id)}" }
        glDeleteShader(vs)
        glDeleteShader(fs)
    }

    fun use() = glUseProgram(id)

    fun at(name: String): Int = locations.getOrPut(name) { glGetUniformLocation(id, name) }

    fun int(name: String, v: Int) = glUniform1i(at(name), v)
    fun float(name: String, v: Float) = glUniform1f(at(name), v)
    fun vec2(name: String, x: Float, y: Float) = glUniform2f(at(name), x, y)
    fun vec3(name: String, v: FloatArray) = glUniform3fv(at(name), 1, v, 0)
    fun vec4s(name: String, v: FloatArray) = glUniform4fv(at(name), v.size / 4, v, 0)
    fun mat4(name: String, v: FloatArray) = glUniformMatrix4fv(at(name), 1, false, v, 0)

    /** A uniform block (GeneratedShaders' `BLOCK_*`) read from `buffer`, at binding point `binding`. */
    fun block(name: String, binding: Int, buffer: UniformBuffer) {
        glUniformBlockBinding(id, glGetUniformBlockIndex(id, name), binding)
        glBindBufferBase(GL_UNIFORM_BUFFER, binding, buffer.id)
    }

    /** Binds `texture` to unit `unit` and the sampler `name` to it. */
    fun texture(name: String, unit: Int, texture: Int) {
        glActiveTexture(GL_TEXTURE0 + unit)
        glBindTexture(GL_TEXTURE_2D, texture)
        int(name, unit)
    }

    private companion object {
        fun compile(type: Int, source: String): Int {
            val shader = glCreateShader(type)
            glShaderSource(shader, source)
            glCompileShader(shader)
            val ok = IntArray(1)
            glGetShaderiv(shader, GL_COMPILE_STATUS, ok, 0)
            check(ok[0] == GL_TRUE) { "compile: ${glGetShaderInfoLog(shader)}" }
            return shader
        }
    }
}

/** A uniform buffer for a generated shader's struct (GeneratedShaders' classes: their `floats`). */
class UniformBuffer(floats: Int) {
    val id = newBuffer()
    private val data = floats(floats)

    init {
        glBindBuffer(GL_UNIFORM_BUFFER, id)
        glBufferData(GL_UNIFORM_BUFFER, floats * 4, null, GL_DYNAMIC_DRAW)
        glBindBuffer(GL_UNIFORM_BUFFER, 0)
    }

    fun write(floats: FloatArray) {
        data.clear()
        data.put(floats).flip()
        glBindBuffer(GL_UNIFORM_BUFFER, id)
        glBufferSubData(GL_UNIFORM_BUFFER, 0, floats.size * 4, data)
        glBindBuffer(GL_UNIFORM_BUFFER, 0)
    }
}

/** Bytes from the core (f32s, little-endian) as a buffer GL can read. */
fun direct(bytes: ByteArray): ByteBuffer =
    ByteBuffer.allocateDirect(bytes.size).order(ByteOrder.nativeOrder()).apply {
        // The core writes little-endian, which every Android ABI is.
        put(bytes)
        flip()
    }

fun direct(floats: FloatArray): FloatBuffer =
    ByteBuffer.allocateDirect(floats.size * 4).order(ByteOrder.nativeOrder()).asFloatBuffer().apply {
        put(floats)
        flip()
    }

/** An empty buffer of `count` floats for GL to read. */
fun floats(count: Int): FloatBuffer = ByteBuffer.allocateDirect(count * 4).order(ByteOrder.nativeOrder()).asFloatBuffer()

fun newBuffer(): Int = IntArray(1).also { glGenBuffers(1, it, 0) }[0]
fun newVertexArray(): Int = IntArray(1).also { glGenVertexArrays(1, it, 0) }[0]
fun newTexture(): Int = IntArray(1).also { glGenTextures(1, it, 0) }[0]
fun newFramebuffer(): Int = IntArray(1).also { glGenFramebuffers(1, it, 0) }[0]

/** A texture of floats, `width` by `height` texels of `channels` (1 or 4), read with texelFetch. */
fun floatTexture(width: Int, height: Int, channels: Int, data: ByteBuffer?, texture: Int = newTexture()): Int {
    glBindTexture(GL_TEXTURE_2D, texture)
    val (internal, format) = if (channels == 1) GL_R32F to GL_RED else GL_RGBA32F to GL_RGBA
    glTexImage2D(GL_TEXTURE_2D, 0, internal, width, height, 0, format, GL_FLOAT, data)
    // Float textures can't be filtered in ES 3.0: without NEAREST they read as nothing.
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_NEAREST)
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_NEAREST)
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_CLAMP_TO_EDGE)
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_CLAMP_TO_EDGE)
    return texture
}

/** The GLSL ES 3.00 header for what an app draws itself, outside the shared shaders (VideoRecorder's overlay). */
const val HEADER = """#version 300 es
precision highp float;
precision highp int;
precision highp sampler2D;
"""

/** How many texels wide the data textures are (samples, runs, cables); rows follow (shared/shaders/runs.wgsl). */
const val DATA_WIDTH = 1024

/** vec4s (16 bytes each) laid out DATA_WIDTH a row, padded to whole rows. */
fun dataTexture(bytes: ByteArray): Int {
    val texels = maxOf(1, bytes.size / 16)
    val rows = (texels + DATA_WIDTH - 1) / DATA_WIDTH
    val padded = bytes.copyOf(rows * DATA_WIDTH * 16)
    return floatTexture(DATA_WIDTH, rows, 4, direct(padded))
}

/** An RGBA8 texture, filtered, to draw into or sample. */
fun colorTexture(width: Int, height: Int, pixels: ByteBuffer? = null, texture: Int = newTexture()): Int {
    glBindTexture(GL_TEXTURE_2D, texture)
    glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA8, width, height, 0, GL_RGBA, GL_UNSIGNED_BYTE, pixels)
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_LINEAR)
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_LINEAR)
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_CLAMP_TO_EDGE)
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_CLAMP_TO_EDGE)
    return texture
}

/** A framebuffer drawing into `texture`. */
fun framebufferFor(texture: Int): Int {
    val fb = newFramebuffer()
    glBindFramebuffer(GL_FRAMEBUFFER, fb)
    glFramebufferTexture2D(GL_FRAMEBUFFER, GL_COLOR_ATTACHMENT0, GL_TEXTURE_2D, texture, 0)
    check(glCheckFramebufferStatus(GL_FRAMEBUFFER) == GL_FRAMEBUFFER_COMPLETE) { "framebuffer incomplete" }
    glBindFramebuffer(GL_FRAMEBUFFER, 0)
    return fb
}

fun Int.rgb(): FloatArray = floatArrayOf(((this shr 16) and 255) / 255f, ((this shr 8) and 255) / 255f, (this and 255) / 255f)
