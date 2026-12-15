/* slot's flat view of rc_client: plain structs and functions so the Rust side never depends on
 * rcheevos' struct layouts. */
#include "rc_client.h"
#include "rc_api_runtime.h"
#include "rc_api_user.h"
#include "rc_libretro.h"

#include <stdlib.h>
#include <string.h>

typedef struct slot_ra_ach {
  uint32_t id;
  uint32_t points;
  int64_t unlock_time;
  uint8_t state;
  uint8_t unlocked;
  uint8_t type;
  uint8_t bucket;
  float measured_percent;
  float rarity;
  const char* title;
  const char* description;
  char badge_name[8];
} slot_ra_ach;

static void slot_ra_fill(const rc_client_achievement_t* a, slot_ra_ach* o) {
  o->id = a->id;
  o->points = a->points;
  o->unlock_time = (int64_t)a->unlock_time;
  o->state = a->state;
  o->unlocked = a->unlocked;
  o->type = a->type;
  o->bucket = a->bucket;
  o->measured_percent = a->measured_percent;
  o->rarity = a->rarity;
  o->title = a->title;
  o->description = a->description;
  memcpy(o->badge_name, a->badge_name, sizeof(o->badge_name));
}

int slot_ra_achievement(rc_client_t* client, uint32_t id, slot_ra_ach* out) {
  const rc_client_achievement_t* a = rc_client_get_achievement_info(client, id);
  if (!a)
    return 0;
  slot_ra_fill(a, out);
  return 1;
}

/* Every core achievement of the loaded game, up to max; returns how many there are. */
uint32_t slot_ra_core_achievements(rc_client_t* client, slot_ra_ach* out, uint32_t max) {
  uint32_t n = 0, b, i;
  rc_client_achievement_list_t* list = rc_client_create_achievement_list(client,
      RC_CLIENT_ACHIEVEMENT_CATEGORY_CORE, RC_CLIENT_ACHIEVEMENT_LIST_GROUPING_LOCK_STATE);
  if (!list)
    return 0;
  for (b = 0; b < list->num_buckets; b++) {
    for (i = 0; i < list->buckets[b].num_achievements; i++) {
      if (n < max)
        slot_ra_fill(list->buckets[b].achievements[i], &out[n]);
      n++;
    }
  }
  rc_client_destroy_achievement_list(list);
  return n;
}

uint32_t slot_ra_event(const rc_client_event_t* event, uint32_t* achievement_id, const char** error) {
  *achievement_id = event->achievement ? event->achievement->id : 0;
  *error = event->server_error ? event->server_error->error_message : NULL;
  return event->type;
}

/* [core achievements, unlocked, core points, unlocked points] */
void slot_ra_summary(const rc_client_t* client, uint32_t out[4]) {
  rc_client_user_game_summary_t s;
  memset(&s, 0, sizeof(s));
  rc_client_get_user_game_summary(client, &s);
  out[0] = s.num_core_achievements;
  out[1] = s.num_unlocked_achievements;
  out[2] = s.points_core;
  out[3] = s.points_unlocked;
}

uint32_t slot_ra_game(const rc_client_t* client, const char** title, const char** hash) {
  const rc_client_game_t* g = rc_client_get_game_info(client);
  if (!g) {
    *title = NULL;
    *hash = NULL;
    return 0;
  }
  *title = g->title;
  *hash = g->hash;
  return g->id;
}

const char* slot_ra_user(const rc_client_t* client, const char** token) {
  const rc_client_user_t* u = rc_client_get_user_info(client);
  if (!u) {
    *token = NULL;
    return NULL;
  }
  *token = u->token;
  return u->username;
}

static int slot_ra_take(int result, rc_api_request_t* request, char** url, char** post) {
  *url = NULL;
  *post = NULL;
  if (result == RC_OK) {
    *url = strdup(request->url);
    if (request->post_data)
      *post = strdup(request->post_data);
  }
  rc_api_destroy_request(request);
  return result == RC_OK;
}

/* A late award for an unlock earned offline, backdated by seconds_since_unlock. */
int slot_ra_award_request(const char* user, const char* token, uint32_t achievement_id,
                          const char* hash, uint32_t seconds_since_unlock, char** url, char** post) {
  rc_api_award_achievement_request_t p;
  rc_api_request_t request;
  memset(&p, 0, sizeof(p));
  p.username = user;
  p.api_token = token;
  p.achievement_id = achievement_id;
  p.hardcore = 0;
  p.game_hash = hash;
  p.seconds_since_unlock = seconds_since_unlock;
  return slot_ra_take(rc_api_init_award_achievement_request(&request, &p), &request, url, post);
}

/* The achievements (with their types) for a game, found by its ROM hash. */
int slot_ra_sets_request(const char* user, const char* token, const char* hash, char** url, char** post) {
  rc_api_fetch_game_sets_request_t p;
  rc_api_request_t request;
  memset(&p, 0, sizeof(p));
  p.username = user;
  p.api_token = token;
  p.game_hash = hash;
  return slot_ra_take(rc_api_init_fetch_game_sets_request(&request, &p), &request, url, post);
}

/* Which achievements of a game the player has (casual). */
int slot_ra_unlocks_request(const char* user, const char* token, uint32_t game_id, char** url, char** post) {
  rc_api_fetch_user_unlocks_request_t p;
  rc_api_request_t request;
  memset(&p, 0, sizeof(p));
  p.username = user;
  p.api_token = token;
  p.game_id = game_id;
  p.hardcore = 0;
  return slot_ra_take(rc_api_init_fetch_user_unlocks_request(&request, &p), &request, url, post);
}

void slot_ra_free(char* s) {
  free(s);
}

void* slot_ra_regions_new(const struct retro_memory_map* mmap,
                          rc_libretro_get_core_memory_info_func get_info, uint32_t console_id) {
  rc_libretro_memory_regions_t* r = (rc_libretro_memory_regions_t*)calloc(1, sizeof(*r));
  if (!r)
    return NULL;
  if (!rc_libretro_memory_init(r, mmap, get_info, console_id)) {
    free(r);
    return NULL;
  }
  return r;
}

uint32_t slot_ra_regions_read(const void* regions, uint32_t address, uint8_t* buffer, uint32_t num_bytes) {
  return rc_libretro_memory_read((const rc_libretro_memory_regions_t*)regions, address, buffer, num_bytes);
}

uint32_t slot_ra_regions_size(const void* regions) {
  return (uint32_t)((const rc_libretro_memory_regions_t*)regions)->total_size;
}

void slot_ra_regions_free(void* regions) {
  free(regions);
}

#include "rhash/md5.h"

/* md5 of a ROM, as lowercase hex: RetroAchievements' hash for GB, GBC and GBA games. */
void slot_ra_md5(const uint8_t* data, size_t len, char out[33]) {
  static const char hex[] = "0123456789abcdef";
  md5_state_t state;
  md5_byte_t digest[16];
  int i;
  md5_init(&state);
  while (len > 0) {
    size_t n = len > 0x40000000 ? 0x40000000 : len;
    md5_append(&state, data, (int)n);
    data += n;
    len -= n;
  }
  md5_finish(&state, digest);
  for (i = 0; i < 16; i++) {
    out[i * 2] = hex[digest[i] >> 4];
    out[i * 2 + 1] = hex[digest[i] & 15];
  }
  out[32] = 0;
}
