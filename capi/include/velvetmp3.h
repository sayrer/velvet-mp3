/* Velvet MP3. Public domain (CC0-1.0), or 0BSD at your option.
 *
 *   velvet_config c = velvet_defaults(44100, 2);
 *   c.mode = VELVET_CBR; c.kbps = 128;
 *   velvet_status status;
 *   velvet_encoder *e = velvet_new(&c, &status);
 *   if (!e) fail(velvet_error_text(status));
 *   while (there is input) {
 *       status = velvet_push_interleaved(e, samples, frames);
 *       if (status != VELVET_OK) break;
 *       write(file, velvet_output(e), velvet_output_size(e));
 *   }
 *   if (status == VELVET_OK) status = velvet_finish(e);
 *   if (status == VELVET_OK) {
 *       write(file, velvet_output(e), velvet_output_size(e));
 *       seek to the start of the file, then
 *       write(file, velvet_header(e), velvet_header_size(e));     (skip this for a live stream)
 *   }
 *   velvet_free(e);
 *
 * An encoder may move between threads, but only one may use it at a time. */
#ifndef VELVETMP3_H
#define VELVETMP3_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct velvet_encoder velvet_encoder;

typedef enum {
    VELVET_CBR = 0, /* MPEG-1: 32 40 48 56 64 80 96 112 128 160 192 224 256 320
                       MPEG-2/2.5: 8 16 24 32 40 48 56 64 80 96 112 128 144 160 */
    VELVET_ABR = 1, /* average kbps: MPEG-1 32 to 320, MPEG-2/2.5 8 to 160 */
    VELVET_VBR = 2  /* constant quality: `quality` from 0 (best) to below 10 (smallest), sized like LAME's -V */
} velvet_mode;

typedef enum {
    VELVET_OK = 0,
    VELVET_BAD_CHANNELS = 1,    /* not 1 or 2 */
    VELVET_BAD_SAMPLE_RATE = 2, /* see velvet_config */
    VELVET_BAD_BITRATE = 3,
    VELVET_BAD_QUALITY = 4,
    VELVET_BAD_CALL = 5,     /* null pointer, impossible size, or a call after velvet_finish */
    VELVET_INTERNAL_ERROR = 6, /* a bug; the encoder can only be freed */
    VELVET_BAD_TAG = 7       /* see velvet_tag */
} velvet_status;

typedef struct {
    uint32_t sample_rate; /* of the input: 8000 11025 12000 16000 22050 24000 32000 44100 48000 64000 88200 96000
                             176400 192000 */
    uint32_t channels;
    int32_t mode; /* velvet_mode */
    uint32_t kbps;
    float quality;
    uint32_t threads; /* 0: one per processor core. The output is the same for any number. */
    int32_t live;     /* not 0: delay the output by about one second instead of six, at a small loss in quality */
    uint32_t output_rate; /* MPEG-1: 32000 44100 48000, MPEG-2: 16000 22050 24000, MPEG-2.5: 8000 11025 12000.
                             0 selects MPEG-1 when the requested bitrate allows it. */
} velvet_config;

/* VBR quality 2, all cores, automatic output rate. */
velvet_config velvet_defaults(uint32_t sample_rate, uint32_t channels);

/* Null if the configuration is not valid; `status` (may be null) says why. */
velvet_encoder *velvet_new(const velvet_config *config, velvet_status *status);

/* `frames`: samples per channel. Floats have a full scale of 1; samples beyond it are clipped. Every push replaces
 * the output, also one that fails: then the output is empty, so nothing is written twice. Only a push after
 * velvet_finish changes nothing. */
velvet_status velvet_push(velvet_encoder *e, const float *left, const float *right, size_t frames); /* right: null for mono */
velvet_status velvet_push_interleaved(velvet_encoder *e, const float *pcm, size_t frames);
velvet_status velvet_push_interleaved_i16(velvet_encoder *e, const int16_t *pcm, size_t frames);

/* Encodes what is left. After this only the output and the header may be read, and both stay as they are until
 * velvet_free: further pushes and a second velvet_finish return VELVET_BAD_CALL and change nothing. */
velvet_status velvet_finish(velvet_encoder *e);

/* What the last push or finish produced; often empty. The pointer is valid until the next push or finish with this
 * encoder. After VELVET_INTERNAL_ERROR the output is not the whole of what that call should have produced. */
const uint8_t *velvet_output(const velvet_encoder *e);
size_t velvet_output_size(const velvet_encoder *e);

/* After velvet_finish: bytes that replace the first ones of the stream. They give players the length, exact
 * seeking, and gapless playback. Empty before, and if velvet_finish failed. */
const uint8_t *velvet_header(const velvet_encoder *e);
size_t velvet_header_size(const velvet_encoder *e);

/* Sample rate of the stream. */
uint32_t velvet_output_rate(const velvet_encoder *e);

void velvet_free(velvet_encoder *e); /* null is fine */

const char *velvet_error_text(velvet_status status);

/* An ID3v2.3 tag, to be written in front of the stream. Text is UTF-8. */
typedef struct velvet_tag velvet_tag;

velvet_tag *velvet_tag_new(void); /* null only after an internal error; the functions below then return VELVET_BAD_CALL */

/* A text by the name of its frame: "TIT2" title, "TPE1" artist, "TALB" album, "TYER" year, "TRCK" track, "TCON"
 * genre, "COMM" comment, or any other text frame but TXXX. */
velvet_status velvet_tag_text(velvet_tag *t, const char *name, const char *text);

/* A JPEG or PNG file. */
velvet_status velvet_tag_cover(velvet_tag *t, const uint8_t *image, size_t size);

/* A chapter, in any order; it ends where the next one starts. `link` and `image` may be null. */
velvet_status velvet_tag_chapter(velvet_tag *t, uint32_t start_ms, const char *title, const char *link, const uint8_t *image,
                             size_t size);

/* The tag; null if it is too big or `t` is null. Valid until the next call with this tag. The duration is where the
 * last chapter ends. It does not change the size, so a tag with a guess can be overwritten after encoding. */
const uint8_t *velvet_tag_bytes(velvet_tag *t, uint32_t duration_ms, size_t *size);

void velvet_tag_free(velvet_tag *t); /* null is fine */

#ifdef __cplusplus
}
#endif
#endif
