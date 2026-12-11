# Python 测试 → Rust 测试 对照表

目的：以后删除 1.3.5 的 Python 代码（`main.py`、`api/`、`core/`、`ui/`、`tests/` 等）之前，确认这些测试里写下的行为在 Rust 里也有测试保护。**现在每一行都是“已移植”**：删除 Python 代码不会丢掉测试保护。

写法：`文件` `测试名`。`xxt-core` 的单元测试在 `rust/crates/xxt-core/src/<模块>.rs` 的 `tests` 里；`tests/*.rs` 是集成测试（每个文件一个进程）。

答案匹配类的测试是**fixture 比较**：`rust/tools/gen_matching_fixtures.py` / `gen_decode_fixtures.py` 用 Python 代码算出期望值，`matching_parity.rs` / `decode_parity.rs` 逐条比较。删除 Python 代码后这些 fixture 文件保留，作为固定的期望值。

## 场景测试（本机模拟超星）

`xxt-core/tests/common/mock.rs` 是本机模拟的超星（课程、章节列表、任务点卡片、视频状态、进度上报），`common/scene.rs` 用它跑一次完整的 `run::run`：每个场景可以用钩子改任意请求的回答，记录每个请求（地址、参数、表单正文、时间）。等待时间用 **debug 构建专用**的 `rules::override_for_tests` 缩短（`chapter.max_tries`、`captcha.cooldown`、`video.confirm_checks`、`manual.relogin_every`、`live.report_every`；只接受内置规则里已有、类型相同的键，发行构建里没有这个函数）。

| 文件 | 场景 |
| --- | --- |
| `scenario_chapters.rs` | 章节出错 → 重试 → 重新登录 → 再试 → 停止（退出码 2，原因写明章节和最后错误）；同课程其他章节照常完成；未开放章节 `continue` / `retry`；锁定章节等前一章、超星开放后同一次运行里完成；一直打不开时后面的锁定章节一次放弃 |
| `scenario_video.rs` | 结尾由任务点卡片确认（只一次结尾上报）；一直不确认 → 查看卡片、再上报一次 → “待确认”、不算失败、补漏再试；验证码过不去 → 冷却、重新登录、重新开始本章，超过次数直接提醒用户、运行继续 |
| `scenario_work.rs` | 章节检测用题库答题并提交（表单字段逐个核对、成绩页全对）；覆盖率不够只保存；已批阅 / 教师未创建跳过；已截止先“正在确认”再提醒；重新读取时已不在 → 撤回；同一原因反复失败 → 交给用户、不重新登录、运行继续 |
| `scenario_homework_live.rs` | 作业列表（只做未完成且未截止的）、答题提交 / 只保存、没有题目的转提醒（urgent）；课堂活动只提醒进行中的随堂练习；直播逐分钟上报、卡片确认完成；上报连续被拒 → 停止观看并提醒；`auto_live` 关闭不观看 |
| `scenario_media.rs` | 两章同时进行时视频轮流播放、一章里先做课件再看视频；`parallel_media` 同时播放；暂停时间不算观看时长；问卷、讨论先确认再提醒 |
| `e2e_mock.rs` | 完整的一次运行：cookies 登录、课程、章节、视频上报直到确认、完成情况、用户名打码 |
| `xxt-android/tests/run_mock.rs` | 手机桥对同一个模拟服务器跑一次：事件、课程选择回答、退出码、cookies 加密保存 |

## 核心任务逻辑（`xxt-core`）

| Python 测试 | 状态 | Rust 测试 |
| --- | --- | --- |
| test_media_type.py | 已移植 | `decode.rs` `media_type_player_module_wins_then_file_name`、`video_job_carries_its_media_type`；已知类型不换另一种重试：`scenario_video.rs`（视频只按视频处理） |
| test_file_types.py | 已移植 | `decode.rs` `file_kinds`、`file_labels`、`files_with_unusual_card_types_are_handled`、`manual_list_labels` |
| test_chapter_content.py | 已移植 | `decode.rs` `unknown_card_types_are_kept_not_dropped`、`kind_comes_from_the_card_fields`、`page_without_a_form_has_no_questions`；`matching.rs` `empty_work_pages_are_classified`；空页面 NEEDS_USER：`scenario_work.rs` `closed_test_is_confirmed_then_left_to_the_user`；任务点读取 HTTP 出错按失败：`scenario_chapters.rs` `chapter_errors_relogin_then_stop`；只有文字的章节：`locked_chapters_wait_and_open_in_order` |
| test_manual_tasks.py | 已移植 | `manual.rs` `report_checks_first_once_then_confirm_pushes_and_lists`、`urgent_skips_checking_dismiss_and_resolve_take_back`、`labels_and_keys`；`protocol.rs` `previews_bad_payloads_and_glued_bars`（事件行）；`scenario_media.rs` `tasks_the_program_cannot_do_become_reminders`；桌面弹窗列表：`xxt-desktop` 由事件驱动，事件格式同上 |
| test_work_check.py | 已移植 | `matching_parity.rs` `result_pages_match`、`text_helpers_match`（fixture） |
| test_work_marks.py | 已移植 | `matching_parity.rs` `result_pages_match`；`matching.rs` `graded_pages_are_detected` |
| test_v134_fixes.py | 已移植 | fixture（部首字、短选项、错字）；`images.rs` `relative_address_is_completed`；`answer.rs` `content_filter_switches_question_only`、`refused_by_moderation_goes_to_the_backup_and_the_primary_stays`；`net.rs` `retries_after_a_network_error`；视频一次一个 / 先做非视频：`scenario_media.rs` `one_video_at_a_time_and_other_tasks_first`；断开的正文算网络错误：`http.rs` `cut_off_body_is_a_network_error`；标准输出断开不退出：`xxt-worker/tests/closed_stdout.rs` `a_closed_stdout_does_not_end_the_run` |
| test_ai_failover.py | 已移植 | `aiproviders.rs` 全部；`answer.rs` `primary_answers`、`switches_on_service_errors`、`a_refused_question_does_not_switch`、`failed_service_is_skipped_next_time_then_tried_first_again`、`wrong_key_is_skipped_for_the_run`、`all_fail_raises_the_last_error_and_all_down_are_still_tried`、`one_service_behaves_as_before`、`start_check_needs_any_one_working_service`。1.3.6 有意的差异：手机也接受局域网 http（`xxt-android` `custom_providers_allow_the_home_network`） |
| test_v130_ai_cost.py | 已移植 | `answer.rs` `system_prompt_is_short_fixed_and_keeps_the_rules_that_matter`、`single_question_request`、`seven_questions_take_two_requests`、`a_question_the_batch_skipped_is_asked_alone`、`an_unreadable_batch_reply_falls_back_to_one_by_one`、`questions_with_images_are_not_batched`、`batch_of_one_setting_asks_each_question`、`redo_feedback_reaches_the_question_it_is_about`、`redo_only_asks_the_questions_marked_wrong`、`feedback_that_cannot_be_matched_asks_everything_again` |
| test_answer_origin.py | 已移植 | `answer.rs` `cache_round_trip`、`fallback_records_who_answered_and_the_cache_keeps_it`、`old_cache_without_origin_counts_as_bank`；面板徽标：`xxt-desktop` `app.rs` `quiz_rows_for_the_panel` |
| test_images.py | 已移植 | `images.rs` `other_addresses_unchanged_deduplicated_and_capped`；`answer.rs` `image_modes_direct_transcribe_and_off`、`auto_switches_to_text_when_images_are_refused` |
| test_network_recovery.py | 已移植 | `net.rs` 全部 6 个 |
| test_pause.py | 已移植 | `pause.rs` `waits_while_the_flag_exists_and_reports_the_pause`；`scenario_media.rs` `pause_is_not_watching_time` |
| test_v130_telemetry.py | 已移植 | `telemetry.rs` `keys_whitelisted_and_scrubbed`、`queue_whitelist_crashes_and_switching_off`、`upload_clears_the_queue_only_when_accepted`、`upload_address_rules`；直播：`live.rs` `watched_minute_by_minute`、`no_status_refused_reports_and_early_finish`；统计项计数：`scheduler.rs` `only_a_chapter_given_up_counts_its_failed_kinds` |
| test_v133_telemetry_host.py | 已移植 | `telemetry.rs` `pinned_cert_parses`、`upload_address_rules`（默认地址固定证书，覆盖地址只接受 https / 127.0.0.1） |
| test_v130_live.py | 已移植 | `chaoxing.rs` `live_card_matches_by_property`、`cards_match_by_any_of_their_ids_but_never_by_empty_ones`；`live.rs` 全部；`card_state` / `live_confirmed` / `do_finish`：`scenario_homework_live.rs` `live_watched_and_confirmed_on_its_card`、`refused_live_reports_go_to_the_user`、`live_not_watched_when_auto_live_is_off` |
| test_v133_live_json（在 test_v130_live.py 里） | 已移植 | `live.rs` `accepted_both_formats` |
| test_v130_stability.py | 已移植 | `log.rs` `logs_are_kept_thirty_days_and_never_more_than_the_cap`；`chaoxing.rs` `name_is_masked`；视频结尾上报和卡片确认：`scenario_video.rs` `end_confirmed_by_the_task_card`、`never_confirmed_is_pending_not_failed`；锁定章节：`scenario_chapters.rs` `locked_chapters_wait_and_open_in_order`；断线重新登录：`chapter_errors_relogin_then_stop`；手动任务撤回：`scenario_work.rs` `reminder_taken_back_when_the_chapter_no_longer_lists_it` |
| test_v130_manual_confirm.py | 已移植 | `scenario_work.rs` `closed_test_is_confirmed_then_left_to_the_user`（重新读取、到时间重新登录、能做的再试、仍在才提醒）、`reminder_taken_back_when_the_chapter_no_longer_lists_it`；urgent 跳过确认：`manual.rs` `urgent_skips_checking_dismiss_and_resolve_take_back`、`scenario_video.rs` `captcha_restarts_then_left_to_the_user` |
| test_v129.py | 已移植 | `matching.rs` `graded_pages_are_detected`；`captcha.rs` `three_tries_before_giving_up`、`png_is_read_and_a_redirect_passes`；验证码冷却、重新登录不计次、超过次数交给用户：`scenario_video.rs` `captcha_restarts_then_left_to_the_user`；已批阅不提交：`scenario_work.rs` `graded_and_not_created_are_skipped`；反馈链接：`telemetry.rs` `queue_whitelist_crashes_and_switching_off` |
| test_v131_fixes.py | 已移植 | 统计名白名单：`telemetry.rs` `keys_whitelisted_and_scrubbed`；放弃的章节只记一次失败：`scheduler.rs` `only_a_chapter_given_up_counts_its_failed_kinds`；识别课程超时（原 Qt 进程对象）：`xxt-desktop` `app.rs` `course_detection_output` |
| test_v135_fixes.py | 已移植 | `scheduler.rs` `same_work_failure_rules`；同一原因交给用户而运行继续：`scenario_work.rs` `same_failure_every_time_goes_to_the_user`；SSL 错误分类：`net.rs` `classifies_errors`（`is_tls`，`run.rs` 的 `login_at_start` 据此给 `SSL_LOGIN_HINT`）；验证码统计：`scenario_video.rs` `captcha_restarts_then_left_to_the_user`（只在真正重新开始时记 restart）；日志打包：`xxt-android` `shared_logs_are_the_newest_three_and_old_zips_go` |
| test_job_processor.py | 已移植 | `scenario_chapters.rs` `not_open_chapter_continue_and_retry`、`chapter_errors_relogin_then_stop`、`other_chapter_still_done_before_the_stop`；`scheduler.rs` `what_runs_automatically` |
| test_retry_relogin.py | 已移植 | `scenario_chapters.rs` `chapter_errors_relogin_then_stop`（重新登录后再试、仍失败停止并写原因） |
| test_video_watch_ratio.py | 已移植 | `chaoxing.rs` `rt_and_passed`；`e2e_mock.rs`（开头 `isdrag=3`、结尾 `4`、`rt`）；`scenario_video.rs`；手机强制 1 倍速：`xxt-android` `save_forces_speed_one_and_keeps_the_key_out_of_the_file` |
| test_homework.py | 已移植 | `scenario_homework_live.rs` `homework_list_answer_submit_and_failures`、`homework_only_saved_when_submit_is_off`、`open_class_activities_are_announced`；课件：`scenario_media.rs` `one_video_at_a_time_and_other_tasks_first` |
| test_completion.py | 已移植 | `scheduler.rs` `report_text`；补漏：`scenario_video.rs` `never_confirmed_is_pending_not_failed`、`scenario_chapters.rs` `not_open_chapter_continue_and_retry`；完成情况：`e2e_mock.rs` |
| test_course_detect.py | 已移植 | `courses.rs` `missing_account_is_code_3`；`run.rs` `filter_keeps_classes_and_falls_back_to_all`；界面解析：`xxt-desktop` `app.rs` `course_detection_output` |
| test_log_and_stop.py | 已移植 | `http.rs` `safe_url_masks_ids`；退出码：`scenario_chapters.rs`（停止 = 2）、`e2e_mock.rs`（0）；界面按退出码决定：`xxt-desktop` `app.rs` `exit_codes_decide_what_happens` |
| test_logger_platform.py | 已移植 | `log.rs` `redacts_longest_first`；`run.rs` `every_secret_in_the_config_is_kept_out_of_logs`；`notification.rs` `pushed_text_is_redacted_and_telegram_escaped` |
| test_secret.py | 已移植 | `secret.rs` 全部 7 个（随机 nonce、错密钥读作空、只加密密钥字段、跳过占位、cookies 加密、DPAPI 中文往返） |
| test_v130_old_config.py | 已移植 | `run.rs` `old_config_is_read_as_left_and_new_options_get_defaults`、`saving_keeps_unknown_keys_and_sections`；`config.rs` `round_trip_like_configparser`、`continuation_lines`、`booleans` |
| test_v130_security.py | 已移植 | `xxt-desktop` `updater.rs` `untrusted_or_unchecked_downloads_are_refused`、`saved_only_when_size_and_sha256_match`；完整路径：`xxt-winsetup/tests/source_rules.rs` `no_program_is_started_by_a_bare_name`、`system_exe_is_in_system32`；`xxt-winsetup` `folder_removal_uses_full_paths_and_refuses_percent` |
| test_updater.py | 已移植 | `xxt-desktop` `updater.rs` `versions_and_assets`、`untrusted_or_unchecked_downloads_are_refused`、`saved_only_when_size_and_sha256_match` |
| test_output_parser.py | 已移植 | `protocol.rs` `lines_round_trip`、`loguru_colors_continuations_and_activities`、`tqdm_frames_and_final_flush`、`previews_bad_payloads_and_glued_bars`、`yes_no_prompt_without_newline_once_then_logged`、`course_list_and_prompts`；`log.rs` `activity_markers`；`xxt-desktop` `worker.rs` `split_characters_wait`、`bytes_that_are_not_utf8_do_not_lose_later_lines`（Rust 任务进程总是输出 UTF-8，GB18030 回退不再需要，测的是不崩溃、不丢后面的行） |
| test_advanced.py | 已移植 | `schema.rs` 全部 9 个（字段唯一、类型、条件指向存在的字段、答题来源选项、模板往返、默认值不写入、答题模式、`ai_config_problem`、每个任务读取的配置键都有控件） |
| test_cloudmodels.py | 已移植 | `cloudmodels.rs` 全部 8 个 |
| test_ai_setup_simple.py | 已移植 | `cloudmodels.rs` `chat_filter`、`test_chat_says_why_in_one_sentence`、`rarely_needed_ai_options_are_folded`、`lists_models_with_the_key_and_explains_failures` |
| test_ai_client.py | 已移植 | `aichat.rs` 全部 6 个（本机 / 局域网地址不走代理、远程要 Key、503 重试、2 次后放弃、401 不重试、连不上） |
| test_localmodels.py | 已移植 | `xxt-desktop` `localmodels.rs` `names`、`probe_finds_a_fake_server`、`several_ports_found_and_dead_ones_skipped` |
| test_videoproxy.py | 已移植 | `xxt-desktop` `videoproxy.rs` `only_chaoxing_hosts`、`pages_and_unknown_tokens`、`forwards_with_referer_ranges_and_falls_back` |
| test_session_manager.py、test_v130_connections.py | 已移植 | `http.rs` `one_session_and_cookies_survive_reset`（这个测试找出了 `reset_connections` 丢 cookies 的问题）、`retries_gets_on_gateway_errors_not_posts` |
| test_onboarding_version.py | 已移植 | `xxt-desktop` `app.rs` `plan_matches_python`、`guide_plan_every_case`、`disclaimer_matches_qml` |
| test_ocr_reference.py | 已移植 | `ocr_samples.rs` 全部 4 个 |
| test_payload.py | 已移植 | `xxt-winsetup` `payload.rs` 全部 6 个（往返、启动器在最前、怪文件名、`../` 越界、shared 和不可能的长度、进度到 1） |

## 换了实现的旧测试（行为在 Rust 对应实现上测）

这些测试测的是 Qt / PyInstaller / Chaquopy / Python 热更新的实现。Rust 版没有这些对象，但它们保护的**行为**在 Rust 对应实现上都有测试：

| Python 测试 | 状态 | Rust 测试（替代） |
| --- | --- | --- |
| test_hotfix.py | 已移植 | Python 代码热更新换成签名规则包：`rules.rs` `manifest_signature_and_candidates`、`merge_takes_known_same_typed_keys`、`versions_compare`、`channel_verify_cache_rollback_revoke_and_fallback`（本机渠道：验签、外来密钥、seq 不回退、撤回、哈希、离线缓存、第 4 次启动判坏、`not_its_fault`、开关、`XXTPLUS_HOTFIX=off`）、`channel_address_only_local_or_this_repository`。Python 的模块查找器没有对应物（规则包只有数据） |
| test_packaging_and_cleanup.py | 已移植 | PyInstaller 裁剪没有对应物；打包内容由 `xxt-winsetup` `payload.rs` 测试和 `build_windows.ps1`（`--selftest` + 逐文件哈希）保护；旧文件清理：`xxt-winsetup` `upgrade_removes_old_task_process_and_internal`、`locked_or_read_only_old_files_do_not_fail_the_upgrade` |
| test_runtime_deps.py | 已移植 | `xxt-winsetup` `webview2.rs` `success_removes_the_bootstrapper`、`download_failure_does_not_run_anything`、`bad_signature_deletes_the_file_and_does_not_run_it`、`still_missing_after_running_reports_the_code`、`an_unsigned_file_is_not_microsoft_signed` |
| test_uninstaller_exe.py | 已移植 | `xxt-uninstall` `app_name_matches_winsetup`；`xxt-winsetup` `names_and_commands`、`needs_register_rules`、`folder_removal_uses_full_paths_and_refuses_percent`、`only_processes_from_the_install_folder_count`、`test_key_is_a_plain_name`；`account.rs` `clears_account` |
| test_desktop_restart.py | 已移植 | `xxt-desktop` `app.rs` `exit_codes_decide_what_happens`、`three_restarts_then_give_up_and_count_again_after_30_minutes`、`hang_only_when_running_and_not_waiting`、`a_restart_gives_the_earlier_answers` |
| test_close_action.py | 已移植 | `xxt-desktop` `app.rs` `close_action_defaults_migrates_and_ignores_bad_values` |
| test_log_model.py | 已移植 | `xxt-desktop` `app.rs` `log_filter_groups_and_visible_text_match_python` |
| test_work_view.py | 已移植 | `xxt-desktop` `app.rs` `quiz_rows_for_the_panel` |
| test_v130_previews.py | 已移植 | `xxt-desktop` `app.rs` `quizzes_keep_six_and_follow_unless_the_user_picked_one`、`ended_video_keeps_the_selection_on_the_same_one`；`preview.rs` `pages_escape_addresses_and_titles` |
| test_preview_recovery.py | 已移植 | `xxt-desktop` `app.rs` `preview_refresh_only_when_refused_and_at_most_every_90_seconds`；`videoproxy.rs` `forwards_with_referer_ranges_and_falls_back` |
| test_android_bridge.py | 已移植 | Chaquopy 和精简 openai 客户端没有对应物；桥的行为：`xxt-android` `bridge.rs` 全部 9 个和 `tests/run_mock.rs`。1.3.6 有意的差异（手机允许局域网接口地址、代理、局域网模型检测）按 Rust 行为测 |
| test_v134_version.py | 已移植 | `telemetry.rs` `version_is_the_workspaces_and_the_phones`（统计带的版本 = workspace 版本，安卓 versionName / versionCode 一致） |

## 维护

- 新的场景测试放进 `xxt-core/tests/scenario_*.rs`：同一文件里的测试共用进程级状态（测试源地址、规则覆盖、数据目录），开头都拿 `scene::SERIAL`。
- 模拟服务器的默认回答只有一门课两个章节；场景要别的内容就在钩子里返回（`mock::chapter_list`、`card_page`、`video_card`，`scene::video_status`、`cards_of`）。模拟的章节列表不会自己变成“已完成”，所以补漏那一遍会再处理一次，断言请求次数时要算上。
- mock 的视频默认 3 秒，少于 5 秒会被当成“已看到结尾”；测正常观看用 `scene::video_status(r, 6)` 以上。
