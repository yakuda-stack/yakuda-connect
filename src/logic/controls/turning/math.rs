// SPDX-License-Identifier: GPL-3.0-or-later

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct M34 {
    pub m: [[f32; 4]; 3],
}

impl M34 {
    pub const IDENTITY: M34 = M34 { m: [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0]] };

    pub fn translation(&self) -> [f32; 3] {
        [self.m[0][3], self.m[1][3], self.m[2][3]]
    }

    pub fn mul(&self, o: &M34) -> M34 {
        let a = &self.m;
        let b = &o.m;
        let mut r = [[0.0f32; 4]; 3];
        for i in 0..3 {
            for j in 0..4 {
                let mut s = a[i][0] * b[0][j] + a[i][1] * b[1][j] + a[i][2] * b[2][j];
                if j == 3 {
                    s += a[i][3];
                }
                r[i][j] = s;
            }
        }
        M34 { m: r }
    }

    pub fn inverse_rigid(&self) -> M34 {
        let a = &self.m;
        let mut r = [[0.0f32; 4]; 3];
        for i in 0..3 {
            for j in 0..3 {
                r[i][j] = a[j][i];
            }
        }
        for row in &mut r {
            row[3] = -(row[0] * a[0][3] + row[1] * a[1][3] + row[2] * a[2][3]);
        }
        M34 { m: r }
    }

    pub fn apply(&self, p: [f32; 3]) -> [f32; 3] {
        let a = &self.m;
        [
            a[0][0] * p[0] + a[0][1] * p[1] + a[0][2] * p[2] + a[0][3],
            a[1][0] * p[0] + a[1][1] * p[1] + a[1][2] * p[2] + a[1][3],
            a[2][0] * p[0] + a[2][1] * p[1] + a[2][2] * p[2] + a[2][3],
        ]
    }

    pub fn yaw_about(pivot: [f32; 3], theta: f32) -> M34 {
        let (s, c) = theta.sin_cos();
        let (px, pz) = (pivot[0], pivot[2]);
        M34 {
            m: [
                [c, 0.0, s, px - (c * px + s * pz)],
                [0.0, 1.0, 0.0, 0.0],
                [-s, 0.0, c, pz - (-s * px + c * pz)],
            ],
        }
    }
}

impl M34 {
    pub fn from_pose(q: [f32; 4], p: [f32; 3]) -> M34 {
        let [x, y, z, w] = q;
        M34 {
            m: [
                [1.0 - 2.0 * (y * y + z * z), 2.0 * (x * y - z * w), 2.0 * (x * z + y * w), p[0]],
                [2.0 * (x * y + z * w), 1.0 - 2.0 * (x * x + z * z), 2.0 * (y * z - x * w), p[1]],
                [2.0 * (x * z - y * w), 2.0 * (y * z + x * w), 1.0 - 2.0 * (x * x + y * y), p[2]],
            ],
        }
    }

    pub fn quaternion(&self) -> [f32; 4] {
        let m = &self.m;
        let trace = m[0][0] + m[1][1] + m[2][2];
        let q = if trace > 0.0 {
            let s = (trace + 1.0).sqrt() * 2.0;
            [(m[2][1] - m[1][2]) / s, (m[0][2] - m[2][0]) / s, (m[1][0] - m[0][1]) / s, 0.25 * s]
        } else if m[0][0] > m[1][1] && m[0][0] > m[2][2] {
            let s = (1.0 + m[0][0] - m[1][1] - m[2][2]).sqrt() * 2.0;
            [0.25 * s, (m[0][1] + m[1][0]) / s, (m[0][2] + m[2][0]) / s, (m[2][1] - m[1][2]) / s]
        } else if m[1][1] > m[2][2] {
            let s = (1.0 + m[1][1] - m[0][0] - m[2][2]).sqrt() * 2.0;
            [(m[0][1] + m[1][0]) / s, 0.25 * s, (m[1][2] + m[2][1]) / s, (m[0][2] - m[2][0]) / s]
        } else {
            let s = (1.0 + m[2][2] - m[0][0] - m[1][1]).sqrt() * 2.0;
            [(m[0][2] + m[2][0]) / s, (m[1][2] + m[2][1]) / s, 0.25 * s, (m[1][0] - m[0][1]) / s]
        };
        let n = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt();
        [q[0] / n, q[1] / n, q[2] / n, q[3] / n]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: [f32; 3], b: [f32; 3]) -> bool {
        a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-5)
    }

    #[test]
    fn yaw_about_keeps_the_pivot_fixed() {
        let pivot = [1.5, 1.7, -2.0];
        let m = M34::yaw_about(pivot, 0.7);
        assert!(close(m.apply(pivot), pivot));
    }

    #[test]
    fn inverse_undoes_transform() {
        let m = M34::yaw_about([0.3, 0.0, 0.9], 1.1).mul(&M34::yaw_about([-2.0, 0.0, 1.0], -0.4));
        let p = [0.2, 1.6, -0.5];
        assert!(close(m.inverse_rigid().apply(m.apply(p)), p));
    }

    #[test]
    fn positive_theta_turns_the_player_right() {
        let z = M34::IDENTITY;
        let z2 = M34::yaw_about([0.0; 3], 0.3).mul(&z);
        let forward_raw = [0.0, 0.0, -1.0];
        let forward_game = z2.inverse_rigid().mul(&M34::IDENTITY).apply(forward_raw);
        assert!(forward_game[0] > 0.0, "forward moved left: {forward_game:?}");
    }

    #[test]
    fn pose_round_trip() {
        let m = M34::yaw_about([0.4, 0.0, -1.2], 2.5).mul(&M34::from_pose(
            [0.1, 0.2, -0.3, 0.927_362],
            [0.5, 1.6, 0.25],
        ));
        let back = M34::from_pose(m.quaternion(), m.translation());
        for r in 0..3 {
            for c in 0..4 {
                assert!((m.m[r][c] - back.m[r][c]).abs() < 1e-4, "{m:?} vs {back:?}");
            }
        }
    }

    #[test]
    fn yaw_quaternion_matches_yaw_about() {
        let theta = 0.8f32;
        let (s, c) = (theta / 2.0).sin_cos();
        let from_q = M34::from_pose([0.0, s, 0.0, c], [0.0; 3]);
        let from_yaw = M34::yaw_about([0.0; 3], theta);
        for r in 0..3 {
            for col in 0..3 {
                assert!((from_q.m[r][col] - from_yaw.m[r][col]).abs() < 1e-6);
            }
        }
    }
}
