export class WindowStore {
  maximized = $state(false);
  fullscreen = $state(false);
  fullscreenPending = false;
  active = $state(true);
}
