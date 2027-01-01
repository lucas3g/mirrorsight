import { backend } from '$lib/backend';
import type { GameVersion } from '$lib/types';
import { settings } from './settings.svelte';

/** Ligas de trade do jogo atual (compartilhado entre a barra de título e Configurações › Geral). */
class LeaguesStore {
  fetched = $state<string[]>([]);
  loading = $state(false);
  error = $state(false);
  private loadedFor: GameVersion | null = null;

  /** A liga salva sempre aparece, mesmo se a API não a listar (ex.: offline). */
  get list(): string[] {
    const current = settings.current?.league;
    return [...new Set([...this.fetched, ...(current ? [current] : [])])];
  }

  async load(game: GameVersion, force = false): Promise<string[]> {
    if (!force && this.loadedFor === game && this.fetched.length > 0) return this.fetched;
    this.loading = true;
    this.error = false;
    try {
      this.fetched = await backend.listLeagues(game);
      this.loadedFor = game;
    } catch {
      this.fetched = [];
      this.error = true;
    } finally {
      this.loading = false;
    }
    return this.fetched;
  }

  /**
   * Liga e build são de cada jogo: trocar de jogo guarda os atuais e volta aos que o outro usava.
   * Na primeira vez, ou se a liga guardada acabou, vai para a liga atual.
   */
  async changeGame(game: GameVersion): Promise<void> {
    if (!settings.current || settings.current.game === game) return;
    const list = await this.load(game, true);
    // Lido depois da espera: as configurações podem ter mudado enquanto a lista carregava.
    const current = settings.current;
    if (!current || current.game === game) return;
    const { league, build_path, build_item_set, build_skill_set } = current;
    const saved = current.other_game;
    // Sem a lista (offline) a liga guardada continua valendo.
    const keep = saved.league && (list.length === 0 || list.includes(saved.league)) ? saved.league : null;
    await settings.update({
      game,
      league: keep ?? list[0] ?? 'Standard',
      build_path: saved.build_path,
      build_item_set: saved.build_item_set,
      build_skill_set: saved.build_skill_set,
      other_game: { league, build_path, build_item_set, build_skill_set },
    });
  }

  async changeLeague(league: string): Promise<void> {
    await settings.update({ league });
  }
}

export const leagues = new LeaguesStore();
